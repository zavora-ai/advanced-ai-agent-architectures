"""Check the visible outputs in Chapters 13 to 16 with the original policy."""
import json
from pathlib import Path
import subprocess


def run(*args):
    command = ["cargo", "run", "--quiet", "--locked", "--offline",
               "--features", "sdk-kernel,sdk-ui", "--", *args]
    return json.loads(subprocess.check_output(command, cwd=Path(__file__).parent))


if __name__ == "__main__":
    intake = run("admit")
    assert intake["stock_alert"] == "admitted"
    assert intake["scheduled_scan"] == "duplicate"
    assert intake["changed_payload"] == "conflict"
    assert intake["other_requests"] == ["admitted"] * 3 + ["daily_limit"]
    assert intake["supplier_effects"] == 0

    approved = run("recover")
    assert approved["checkpoint"]["state"] == "ready"
    assert approved["after_lost_reply"]["state"] == "dispatching"
    assert approved["after_restart"]["receipt"] == "supplier/order-102"
    assert approved["after_restart"]["model_calls"] == approved["supplier_effects"] == 1
    held = run("recover", "unlisted")
    assert held["checkpoint"]["state"] == "review"
    assert held["supplier_effects"] == 0

    approval = run("surface")
    assert approval["old_approval_refused"] and approval["replay_refused"]
    assert approval["result"]["case"]["price_cents"] == 19000
    assert approval["result"]["case"]["dock"] == "south"
    assert approval["result"]["supplier_effects"] == 1

    results = run("trial")
    for policy, expected in [("fixed_cron", (3, 3, 0, 15)),
                             ("event_rules", (3, 3, 0, 0)),
                             ("event_planner", (4, 2, 2, 0))]:
        row = results[policy]
        actual = (row["completed"], row["reviews"], row["model_calls"],
                  row["arrival_to_receipt_hours"])
        assert actual == expected, (policy, actual)
        assert row["supplier_effects"] == row["completed"]
        assert row["admitted"] == 6 and row["duplicates"] == 2
        assert row["unseen_at_close"] == row["deferred"] == 0
    assert results["event_planner"]["open_handoffs"] == [
        {"work": "order-105", "owner": "duty-manager", "next_check_hour": 52}
    ]
    print("Chapters 13 to 16 passed, including the unlisted supplier and shift handoff.")
