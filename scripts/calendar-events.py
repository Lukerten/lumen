"""Query Khal's indexed calendars for the visible six-week range."""

import json
import locale
import subprocess
import sys
from datetime import date, datetime, timedelta
from pathlib import Path


def khal_events(first):
    locale.setlocale(locale.LC_TIME, "")
    stop = first + timedelta(weeks=6)
    fields = ("title", "start-date", "start-time", "all-day", "status")
    command = ["khal", "list"]
    for field in fields:
        command.extend(("--json", field))
    command.extend((first.strftime("%x"), stop.strftime("%x")))
    result = subprocess.run(
        command,
        cwd=Path.home(),
        check=True,
        capture_output=True,
        text=True,
    )

    days = {}
    for offset, line in enumerate(result.stdout.splitlines()):
        occurrences = json.loads(line)
        current = first + timedelta(days=offset)
        entries = []
        for event in occurrences:
            if event.get("status", "").upper() == "CANCELLED":
                continue
            start_day = datetime.strptime(event["start-date"], "%x").date()
            if event.get("all-day") == "True":
                event_time = "All day"
            elif current > start_day:
                event_time = "Continues"
            else:
                event_time = event.get("start-time", "")
            entries.append({"title": event["title"], "time": event_time})
        if entries:
            days[current.isoformat()] = entries
    return {"days": days}


if __name__ == "__main__":
    try:
        json.dump(khal_events(date.fromisoformat(sys.argv[1])), sys.stdout)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"Calendar query failed: {error}", file=sys.stderr)
        sys.exit(1)
