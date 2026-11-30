#import "@local/mindtape:0.5.0": *

#show: task.with(
  title: slot("title", example: "Fix login"),
  x-points: slot("points", kind: "float", example: 3),
)

= Summary

Fix the login.
