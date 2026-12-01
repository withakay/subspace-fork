# Capture frame timing

## Intent

Measure the cost of capture-driven draws without bringing a window to the
foreground or recording the desktop.

## Spec

- `SUBSPACE_CAPTURE_STEPS` accepts `frames:<name>`. It writes
  `<name>.frames` in `SUBSPACE_CAPTURE_DIR`, creating the directory if needed.
- Each line contains two tab-separated numbers, with three decimal places:
  the draw pass start time in milliseconds since the Unix epoch, then its
  elapsed time in milliseconds, measured with a monotonic clock.
- A draw pass draws all open windows. Its elapsed time includes their layout,
  paint and scene submission, not GPU completion or presentation.
- Each mark drains the recorded passes since the previous mark or capture
  start. A mark with no passes writes an empty file.
- Only calls to the capture driver's `draw` helper are measured, including
  `wait` ticks and, on macOS, the draw before a screenshot. Automatic redraws,
  draws for action or key preparation, and `sleep` are not measured.
- Normal app rendering and capture step order stay unchanged. No render counter,
  performance threshold, foreground activation or public API is added.

For example, `wait:100;frames:warmup;wait:500;frames:motion` writes separate
warm-up and motion timing files. These are draw-cost samples, not display frame
rates.

## Delivery

Extend the existing capture step parser and driver. Keep timing data in an
app global, use `SystemTime` for timestamps and `Instant` for durations, and
write the existing text evidence format. Tests use fictional timing samples
and headless contexts; no app or desktop capture is required.

## Tasks

- Add the step, timing collection and file output.
- Test parsing, output units, mark reset, an empty interval and write errors.
- Run the Framework checks and quality gate, and the commit hooks.
