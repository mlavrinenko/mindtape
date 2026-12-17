#import "@local/mindtape:0.4.0": *
#show: task.with(
  title: "Send the order confirmation email",
  status: todo(2026, 9, 25),
  x-priority: (impact: 7, confidence: 1, ease: 5),
  links: edge("depends-on", "fix-the-cart-total-rounding.typ"),
)

= Summary

The email quotes the cart total, so it waits on the rounding fix.
