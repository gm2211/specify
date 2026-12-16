export function tick({ queued, snoozed }, start) {
  if (queued && !snoozed) start();
}
