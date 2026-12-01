#import "@local/mindtape:0.5.0": *

#show: task.with(
  title: "Ship the readable task list",
  status: proposed(2026, 11, 28),
  x-goals: (
    product: (
      readable-tasks: (
        effect: "helps",
        reason: "a reader names the open work in one line",
      ),
    ),
  ),
)

= Summary

The task list shows a wall of prose, and a reader cannot say what is open.
