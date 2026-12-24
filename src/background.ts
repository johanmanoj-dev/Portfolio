const motion = matchMedia('(hover: hover) and (pointer: fine) and (prefers-reduced-motion: no-preference)');
const backdrop = document.body.style;
let frame = 0;
let x = 0;
let y = 0;

function update() {
  frame = 0;
  backdrop.setProperty('--bg-x', x + 'px');
  backdrop.setProperty('--bg-y', y + 'px');
}

function reset() {
  cancelAnimationFrame(frame);
  x = y = 0;
  update();
}

document.addEventListener('pointermove', event => {
  if (!motion.matches || event.pointerType !== 'mouse') return;
  x = (event.clientX / innerWidth - .5) * 100;
  y = (event.clientY / innerHeight - .5) * 64;
  if (!frame) frame = requestAnimationFrame(update);
}, { passive: true });

document.documentElement.addEventListener('pointerleave', reset);
window.addEventListener('blur', reset);
motion.addEventListener('change', reset);
document.addEventListener('visibilitychange', () => {
  if (document.hidden) reset();
});
