use crate::{
    CloseReason, Deadline, Lifecycle, Notification, NotificationEvent, NotificationInput,
    NotificationSnapshot, Urgency, ValidationError, deadline::for_timeout,
};
use std::{collections::BTreeMap, time::Instant};

#[derive(Debug, Default)]
pub struct NotificationStore {
    next_id: u32,
    zen: bool,
    items: BTreeMap<u32, Notification>,
}

impl NotificationStore {
    pub fn set_zen(&mut self, zen: bool) -> Vec<NotificationEvent> {
        self.zen = zen;
        if zen {
            return Vec::new();
        }
        self.items
            .values_mut()
            .filter_map(|item| {
                if item.lifecycle != Lifecycle::Held {
                    return None;
                }
                item.lifecycle = Lifecycle::Ready;
                Some(NotificationEvent::Ready { id: item.id })
            })
            .collect()
    }
    pub fn zen(&self) -> bool {
        self.zen
    }
    pub fn notify(
        &mut self,
        sender: impl Into<String>,
        replaces_id: u32,
        input: NotificationInput,
    ) -> Result<(u32, NotificationEvent), ValidationError> {
        input.validate()?;
        let sender = sender.into();
        let is_replacement = match self.items.get(&replaces_id) {
            Some(existing) if replaces_id != 0 && existing.sender == sender => replaces_id,
            _ => 0,
        };
        let id = if is_replacement == 0 {
            self.allocate_id()
        } else {
            is_replacement
        };
        let generation = self
            .items
            .get(&id)
            .map_or(1, |item| item.generation.wrapping_add(1));
        let lifecycle = if self.zen && input.urgency != Urgency::Critical {
            Lifecycle::Held
        } else {
            Lifecycle::Ready
        };
        self.items.insert(
            id,
            Notification {
                id,
                sender,
                input,
                lifecycle,
                deadline: None,
                generation,
            },
        );
        let event = if is_replacement == 0 {
            NotificationEvent::Added { id }
        } else {
            NotificationEvent::Replaced { id }
        };
        Ok((id, event))
    }
    fn allocate_id(&mut self) -> u32 {
        loop {
            self.next_id = self.next_id.wrapping_add(1).max(1);
            if !self.items.contains_key(&self.next_id) {
                return self.next_id;
            }
        }
    }
    pub fn presented(
        &mut self,
        id: u32,
        now: Instant,
    ) -> Option<(Option<Deadline>, NotificationEvent)> {
        let item = self.items.get_mut(&id)?;
        if item.lifecycle != Lifecycle::Ready {
            return None;
        }
        item.lifecycle = Lifecycle::Presented;
        let deadline = for_timeout(item.input.expire_timeout, now, item.generation);
        item.deadline = deadline.map(|value| value.at);
        Some((deadline, NotificationEvent::Presented { id }))
    }
    pub fn close(
        &mut self,
        id: u32,
        reason: CloseReason,
    ) -> Option<(Notification, NotificationEvent)> {
        self.items
            .remove(&id)
            .map(|notification| (notification, NotificationEvent::Closed { id, reason }))
    }
    pub fn close_for_sender(
        &mut self,
        id: u32,
        sender: &str,
        reason: CloseReason,
    ) -> Option<(Notification, NotificationEvent)> {
        if self.items.get(&id)?.sender != sender {
            return None;
        }
        self.close(id, reason)
    }
    pub fn invoke_action(&self, id: u32, key: &str) -> Option<NotificationEvent> {
        self.can_invoke_action(id, key)
            .then(|| NotificationEvent::ActionInvoked {
                id,
                key: key.to_owned(),
            })
    }
    pub fn close_sender(&mut self, sender: &str) -> Vec<(Notification, NotificationEvent)> {
        let ids = self
            .items
            .iter()
            .filter(|(_, item)| item.sender == sender)
            .map(|(&id, _)| id)
            .collect::<Vec<_>>();
        ids.into_iter()
            .filter_map(|id| self.close(id, CloseReason::Undefined))
            .collect()
    }
    pub fn expire(
        &mut self,
        id: u32,
        generation: u64,
        now: Instant,
    ) -> Option<(Notification, NotificationEvent)> {
        let item = self.items.get(&id)?;
        if item.generation != generation
            || item.lifecycle != Lifecycle::Presented
            || !item.deadline.is_some_and(|at| at <= now)
        {
            return None;
        }
        self.close(id, CloseReason::Expired)
    }
    pub fn can_invoke_action(&self, id: u32, key: &str) -> bool {
        self.items
            .get(&id)
            .is_some_and(|item| item.input.actions.iter().any(|action| action.key == key))
    }
    pub fn get(&self, id: u32) -> Option<&Notification> {
        self.items.get(&id)
    }
    pub fn active(&self) -> impl Iterator<Item = &Notification> {
        self.items.values()
    }
    pub fn snapshot(&self) -> Vec<NotificationSnapshot> {
        self.active().map(NotificationSnapshot::from).collect()
    }

    pub fn popup_snapshot(&self) -> Vec<NotificationSnapshot> {
        self.active()
            .filter(|notification| {
                matches!(
                    notification.lifecycle,
                    Lifecycle::Ready | Lifecycle::Presented
                )
            })
            .map(NotificationSnapshot::from)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    fn input(urgency: Urgency, timeout: i32) -> NotificationInput {
        NotificationInput {
            app_name: "test".into(),
            app_icon: String::new(),
            summary: "hi".into(),
            body: String::new(),
            actions: vec![],
            urgency,
            expire_timeout: timeout,
            image: None,
            hints: Default::default(),
            activation_token: None,
        }
    }
    #[test]
    fn timeout_begins_at_presentation_and_stale_generation_is_ignored() {
        let mut store = NotificationStore::default();
        let (id, _) = store.notify(":1.2", 0, input(Urgency::Normal, 1)).unwrap();
        let old = store.get(id).unwrap().generation;
        assert!(store.presented(id, Instant::now()).is_some());
        store.notify(":1.2", id, input(Urgency::Normal, 0)).unwrap();
        assert!(
            store
                .expire(id, old, Instant::now() + Duration::from_secs(1))
                .is_none()
        );
    }
    #[test]
    fn replacement_requires_same_sender() {
        let mut store = NotificationStore::default();
        let (id, _) = store.notify(":1.2", 0, input(Urgency::Normal, 0)).unwrap();
        assert_ne!(
            store
                .notify(":1.3", id, input(Urgency::Normal, 0))
                .unwrap()
                .0,
            id
        );
    }
    #[test]
    fn zen_holds_then_releases_and_sender_close_scopes() {
        let mut store = NotificationStore::default();
        store.set_zen(true);
        let (id, _) = store.notify(":1.2", 0, input(Urgency::Low, 20)).unwrap();
        assert_eq!(store.get(id).unwrap().lifecycle, Lifecycle::Held);
        assert_eq!(store.set_zen(false), vec![NotificationEvent::Ready { id }]);
        assert!(store.close_sender(":1.3").is_empty());
        let closed_by_owner_loss = store.close_sender(":1.2");
        assert_eq!(closed_by_owner_loss.len(), 1);
        assert_eq!(
            closed_by_owner_loss[0].1,
            NotificationEvent::Closed {
                id,
                reason: CloseReason::Undefined
            }
        );
    }

    #[test]
    fn state_changes_return_events_for_add_replace_present_close() {
        let mut store = NotificationStore::default();
        let (id, added) = store.notify(":1.2", 0, input(Urgency::Normal, 1)).unwrap();
        assert_eq!(added, NotificationEvent::Added { id });
        let (_, replaced) = store.notify(":1.2", id, input(Urgency::Normal, 0)).unwrap();
        assert_eq!(replaced, NotificationEvent::Replaced { id });
        let (_, presented) = store.presented(id, Instant::now()).unwrap();
        assert_eq!(presented, NotificationEvent::Presented { id });
        let (_, closed) = store.close(id, CloseReason::Dismissed).unwrap();
        assert_eq!(
            closed,
            NotificationEvent::Closed {
                id,
                reason: CloseReason::Dismissed
            }
        );
    }

    #[test]
    fn popup_snapshot_hides_held_items_and_serializes_render_data() {
        let mut store = NotificationStore::default();
        store.set_zen(true);
        let (held_id, _) = store.notify(":1.2", 0, input(Urgency::Normal, 0)).unwrap();
        assert!(store.popup_snapshot().is_empty());

        store.set_zen(false);
        let snapshot = store.popup_snapshot();
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].id, held_id);
        assert_eq!(snapshot[0].lifecycle, Lifecycle::Ready);
        let json = serde_json::to_value(&snapshot[0]).unwrap();
        assert_eq!(json["appName"], "test");
        assert_eq!(json["expireTimeout"], 0);
    }
}
