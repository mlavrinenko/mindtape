#import "@local/mindtape:0.5.0": *

#show: task.with(title: slot("title", example: "Track duplicate invoice retries"))

= Symptom

#slot("symptom", example: "A retry can charge the same invoice twice.")
