use crate::{
    CloseReason, Deadline, Lifecycle, Notification, NotificationEvent, NotificationInput,
    NotificationSnapshot, Urgency, ValidationError,
    deadline::{PresentationEnd, for_presentation},
};
use std::{
    collections::BTreeMap,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Default)]
pub struct NotificationStore {
    next_id: u32,
    zen: bool,
    items: BTreeMap<u32, Notification>,
    history: BTreeMap<u32, Notification>,
}

impl NotificationStore {
    pub fn set_zen(&mut self, zen: bool) -> Vec<NotificationEvent> {
        self.zen = zen;
        if zen {
            for item in self.items.values_mut().filter(|item| {
                item.lifecycle == Lifecycle::Ready && item.input.urgency != Urgency::Critical
            }) {
                item.lifecycle = Lifecycle::Held;
            }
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
        let notification = Notification {
            id,
            received_at_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
            sender,
            input,
            lifecycle,
            deadline: None,
            generation,
        };
        self.items.insert(id, notification);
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
            if !self.items.contains_key(&self.next_id) && !self.history.contains_key(&self.next_id)
            {
                return self.next_id;
            }
        }
    }
    pub fn presented(
        &mut self,
        id: u32,
        now: Instant,
        default_timeout_ms: u32,
    ) -> Option<(Deadline, NotificationEvent)> {
        let item = self.items.get_mut(&id)?;
        if item.lifecycle != Lifecycle::Ready {
            return None;
        }
        item.lifecycle = Lifecycle::Presented;
        let deadline = for_presentation(
            item.input.expire_timeout,
            item.input.urgency,
            default_timeout_ms,
            now,
            item.generation,
        );
        item.deadline = Some(deadline);
        Some((deadline, NotificationEvent::Presented { id }))
    }

    pub fn seen_in_center(&mut self, id: u32, generation: u64) -> bool {
        let Some(item) = self.items.get_mut(&id) else {
            return false;
        };
        if item.generation != generation || item.lifecycle == Lifecycle::Retained {
            return false;
        }
        item.lifecycle = Lifecycle::Retained;
        item.deadline = None;
        true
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
    pub fn dismiss(&mut self, id: u32) -> Option<(Notification, NotificationEvent)> {
        self.items.remove(&id).map(|notification| {
            self.history.insert(id, notification.clone());
            (
                notification,
                NotificationEvent::Closed {
                    id,
                    reason: CloseReason::Dismissed,
                },
            )
        })
    }
    pub fn invoke_action(&self, id: u32, key: &str) -> Option<bool> {
        let notification = self.items.get(&id)?;
        notification
            .input
            .actions
            .iter()
            .any(|action| action.key == key)
            .then_some(notification.input.resident)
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
    // Keep the existing daemon's expiry path until it handles popup retirement.
    pub fn expire(
        &mut self,
        id: u32,
        generation: u64,
        now: Instant,
    ) -> Option<(Notification, NotificationEvent)> {
        if self.items.get(&id)?.deadline?.end != PresentationEnd::Expire {
            return None;
        }
        let event = self.finish_presentation(id, generation, now)?;
        Some((self.history.get(&id)?.clone(), event))
    }

    pub fn finish_presentation(
        &mut self,
        id: u32,
        generation: u64,
        now: Instant,
    ) -> Option<NotificationEvent> {
        let item = self.items.get_mut(&id)?;
        let deadline = item.deadline?;
        if deadline.generation != generation || now < deadline.at {
            return None;
        }
        if deadline.end == PresentationEnd::Retain {
            item.lifecycle = Lifecycle::Retained;
            item.deadline = None;
            return Some(NotificationEvent::Retained { id });
        }
        let (notification, event) = self.close(id, CloseReason::Expired)?;
        self.history.insert(id, notification);
        Some(event)
    }
    pub fn get(&self, id: u32) -> Option<&Notification> {
        self.items.get(&id)
    }
    pub fn active(&self) -> impl Iterator<Item = &Notification> {
        self.items.values()
    }
    pub fn clear_history(&mut self, id: u32) -> bool {
        self.history.remove(&id).is_some()
    }
    pub fn snapshot(&self) -> Vec<NotificationSnapshot> {
        self.active().map(NotificationSnapshot::from).collect()
    }
    pub fn history_snapshot(&self) -> Vec<NotificationSnapshot> {
        self.history
            .values()
            .map(|notification| {
                let mut snapshot = NotificationSnapshot::from(notification);
                snapshot.actions.clear();
                snapshot
            })
            .collect()
    }

    pub fn popup_snapshot(&self) -> Vec<NotificationSnapshot> {
        let mut notifications = self
            .active()
            .filter(|notification| {
                matches!(
                    notification.lifecycle,
                    Lifecycle::Ready | Lifecycle::Presented
                )
            })
            .map(NotificationSnapshot::from)
            .collect::<Vec<_>>();
        notifications.sort_by_key(|notification| {
            (notification.urgency != Urgency::Critical, notification.id)
        });
        notifications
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
            resident: false,
            expire_timeout: timeout,
            image: None,
            hints: Default::default(),
            activation_token: None,
        }
    }
    #[test]
    fn timeout_begins_at_presentation_and_stale_generation_is_ignored() {
        let now = Instant::now();
        let mut store = NotificationStore::default();
        let (id, _) = store.notify(":1.2", 0, input(Urgency::Normal, 1)).unwrap();
        assert!(store.get(id).unwrap().deadline.is_none());
        let (old, _) = store.presented(id, now, 5_000).unwrap();
        assert_eq!(old.at, now + Duration::from_millis(1));

        store.notify(":1.2", id, input(Urgency::Normal, 0)).unwrap();
        let (replacement, _) = store.presented(id, now, 5_000).unwrap();
        assert_eq!(
            store.finish_presentation(id, old.generation, replacement.at),
            None
        );
        assert_eq!(store.get(id).unwrap().lifecycle, Lifecycle::Presented);
        assert!(store.history_snapshot().is_empty());
    }

    #[test]
    fn default_timeout_uses_ui_configuration() {
        let now = Instant::now();
        let mut store = NotificationStore::default();
        let (normal_id, _) = store.notify(":1.2", 0, input(Urgency::Normal, -1)).unwrap();
        let (deadline, _) = store.presented(normal_id, now, 7_000).unwrap();
        assert_eq!(deadline.at, now + Duration::from_secs(7));
        assert_eq!(deadline.end, PresentationEnd::Expire);
    }

    #[test]
    fn persistent_popups_make_room_without_closing_active_actions() {
        let now = Instant::now();
        for (urgency, timeout, default_timeout) in [
            (Urgency::Normal, 0, 7_000),
            (Urgency::Normal, -1, 0),
            (Urgency::Critical, -1, 7_000),
            (Urgency::Critical, 1_000, 7_000),
        ] {
            let mut store = NotificationStore::default();
            let mut first = input(urgency, timeout);
            first.actions.push(crate::Action {
                key: "open".into(),
                label: "Open".into(),
            });
            let (first_id, _) = store.notify(":1.2", 0, first).unwrap();
            let (deadline, _) = store.presented(first_id, now, default_timeout).unwrap();
            let (next_id, _) = store.notify(":1.2", 0, input(urgency, -1)).unwrap();

            assert_eq!(store.popup_snapshot()[0].id, first_id);
            assert!(store.get(next_id).unwrap().deadline.is_none());
            assert!(
                store
                    .finish_presentation(first_id, deadline.generation, now)
                    .is_none()
            );
            assert_eq!(
                store.finish_presentation(first_id, deadline.generation, deadline.at),
                Some(NotificationEvent::Retained { id: first_id })
            );
            assert_eq!(store.popup_snapshot()[0].id, next_id);
            assert_eq!(store.get(first_id).unwrap().lifecycle, Lifecycle::Retained);
            assert_eq!(store.invoke_action(first_id, "open"), Some(false));
            assert!(store.history_snapshot().is_empty());

            store
                .notify(":1.2", first_id, input(urgency, timeout))
                .unwrap();
            assert_eq!(store.popup_snapshot()[0].id, first_id);
            assert_eq!(store.get(first_id).unwrap().lifecycle, Lifecycle::Ready);
        }
    }

    #[test]
    fn action_invocation_reports_whether_notification_is_resident() {
        let mut store = NotificationStore::default();
        let mut normal = input(Urgency::Normal, 0);
        normal.actions.push(crate::Action {
            key: "open".into(),
            label: "Open".into(),
        });
        let (normal_id, _) = store.notify(":1.2", 0, normal).unwrap();
        assert_eq!(store.invoke_action(normal_id, "open"), Some(false));
        assert_eq!(store.invoke_action(normal_id, "missing"), None);

        let mut resident = input(Urgency::Normal, 0);
        resident.resident = true;
        resident.actions.push(crate::Action {
            key: "open".into(),
            label: "Open".into(),
        });
        let (resident_id, _) = store.notify(":1.2", 0, resident).unwrap();
        assert_eq!(store.invoke_action(resident_id, "open"), Some(true));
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
    fn held_notifications_can_be_replaced_and_closed_before_display() {
        let mut store = NotificationStore::default();
        store.set_zen(true);
        let (id, _) = store.notify(":1.2", 0, input(Urgency::Normal, 0)).unwrap();
        let mut replacement = input(Urgency::Normal, 0);
        replacement.summary = "updated".into();

        let (replacement_id, event) = store.notify(":1.2", id, replacement).unwrap();
        assert_eq!(replacement_id, id);
        assert_eq!(event, NotificationEvent::Replaced { id });
        assert_eq!(store.get(id).unwrap().lifecycle, Lifecycle::Held);
        assert!(store.popup_snapshot().is_empty());

        assert!(store.close(id, CloseReason::Dismissed).is_some());
        assert!(store.get(id).is_none());
        assert!(store.popup_snapshot().is_empty());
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
        let (_, presented) = store.presented(id, Instant::now(), 5_000).unwrap();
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
        let (critical_id, _) = store
            .notify(":1.2", 0, input(Urgency::Critical, 0))
            .unwrap();
        let snapshot = store.popup_snapshot();
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].id, critical_id);

        store.set_zen(false);
        let snapshot = store.popup_snapshot();
        assert_eq!(snapshot.len(), 2);
        assert_eq!(snapshot[0].id, critical_id);
        assert_eq!(snapshot[1].id, held_id);
        assert_eq!(snapshot[1].lifecycle, Lifecycle::Ready);
        let json = serde_json::to_value(&snapshot[1]).unwrap();
        assert_eq!(json["appName"], "test");
        assert_eq!(json["expireTimeout"], 0);
    }

    #[test]
    fn zen_replay_waits_for_presentation_and_pauses_when_reenabled() {
        let now = Instant::now();
        let mut store = NotificationStore::default();
        store.set_zen(true);
        let (first, _) = store.notify(":1.2", 0, input(Urgency::Normal, 0)).unwrap();
        let (waiting, _) = store.notify(":1.2", 0, input(Urgency::Normal, 1)).unwrap();
        store.set_zen(false);
        assert_eq!(store.popup_snapshot()[0].id, first);
        let (deadline, _) = store.presented(first, now, 5_000).unwrap();
        assert!(store.get(waiting).unwrap().deadline.is_none());

        store.set_zen(true);
        assert_eq!(store.popup_snapshot().len(), 1);
        assert_eq!(store.get(waiting).unwrap().lifecycle, Lifecycle::Held);
        store
            .finish_presentation(first, deadline.generation, deadline.at)
            .unwrap();
        assert!(store.popup_snapshot().is_empty());

        assert_eq!(
            store.set_zen(false),
            vec![NotificationEvent::Ready { id: waiting }]
        );
        assert_eq!(store.popup_snapshot()[0].id, waiting);
        assert!(store.get(waiting).unwrap().deadline.is_none());
    }

    #[test]
    fn expired_notifications_remain_in_history_until_cleared() {
        let now = Instant::now();
        let mut store = NotificationStore::default();
        let (id, _) = store.notify(":1.2", 0, input(Urgency::Normal, 1)).unwrap();
        let (deadline, _) = store.presented(id, now, 5_000).unwrap();
        assert_eq!(
            store.finish_presentation(id, deadline.generation, deadline.at),
            Some(NotificationEvent::Closed {
                id,
                reason: CloseReason::Expired
            })
        );
        assert!(store.get(id).is_none());
        assert_eq!(store.history_snapshot()[0].id, id);

        assert!(store.clear_history(id));
        assert!(store.history_snapshot().is_empty());
        assert!(!store.clear_history(id));
    }

    #[test]
    fn dismissed_notifications_move_to_history_and_clear_removes_them() {
        let mut store = NotificationStore::default();
        let mut notification = input(Urgency::Normal, 0);
        notification.actions.push(crate::Action {
            key: "open".into(),
            label: "Open".into(),
        });
        let (id, _) = store.notify(":1.2", 0, notification).unwrap();

        assert!(store.dismiss(id).is_some());
        assert!(store.get(id).is_none());
        assert_eq!(store.history_snapshot()[0].id, id);
        assert!(store.history_snapshot()[0].actions.is_empty());

        assert!(store.clear_history(id));
        assert!(store.history_snapshot().is_empty());
    }
}
