// A camera flight from the wordmark through successive layers of an ink vortex.
const link = document.querySelector<HTMLAnchorElement>('.company-link')!;
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
const tau = 2 * Math.PI;
const flightMs = 3050;
const { sin, cos, pow, min, max } = Math;

function smooth(a: number, b: number, t: number) {
  const u = min(1, max(0, (t - a) / (b - a)));
  return u * u * (3 - 2 * u);
}

function drawFlight(ctx: CanvasRenderingContext2D, w: number, h: number, origin: DOMRect) {
  const unit = min(w * .36, h * .32);
  const far = Math.hypot(w, h);
  const rays = Array.from({length: 340}, () => ({
    angle: Math.random() * tau,
    depth: Math.random(),
    weight: Math.random() ** 3,
    spin: Math.random() - .5
  }));

  function halo(x: number, y: number, radius: number, alpha: number) {
    if (alpha <= 0 || radius <= 0) return;
    const glow = ctx.createRadialGradient(x, y, 0, x, y, radius);
    glow.addColorStop(0, 'rgba(255,255,255,' + alpha + ')');
    glow.addColorStop(.25, 'rgba(221,231,242,' + alpha * .32 + ')');
    glow.addColorStop(1, 'rgba(215,228,245,0)');
    ctx.fillStyle = glow;
    ctx.fillRect(x-radius, y-radius, 2*radius, 2*radius);
  }

  function star(x: number, y: number, size: number, strength: number) {
    ctx.globalAlpha = strength;
    halo(x,y,size*2,.65);
    ctx.fillStyle = '#fff';
    ctx.beginPath();
    ctx.moveTo(x, y-size);
    ctx.quadraticCurveTo(x,y,x+size*.72,y);
    ctx.quadraticCurveTo(x,y,x,y+size);
    ctx.quadraticCurveTo(x,y,x-size*.72,y);
    ctx.quadraticCurveTo(x,y,x,y-size);
    ctx.fill();
  }

  // Tapered, overlapping brush strokes form the bright moving lip of each layer.
  function rim(r: number, phase: number, alpha: number, outer: boolean) {
    const count = outer ? 46 : 16;
    for (let i=0; i<count; i++) {
      const seed = i * 31.71;
      const start = seed + phase * (1 + .45*sin(seed));
      const length = .28 + 1.4 * (.5 + .5*cos(seed*8));
      const spread = outer ? .13 : .24;
      const width = (i%6 === 0 ? .043 : .009) * r;
      ctx.beginPath();
      for (let j=0; j<=40; j++) {
        const v = 1 - Math.abs(1-j/20);
        const a = start + length*v;
        const drift = spread * (cos(seed*5) * .35 + (1-v)**2 * sin(seed*3));
        const radius = r * (1 + drift + .018*sin(a*5+phase) + .009*cos(a*9-phase))
          + (j>20 ? width*sin(v*Math.PI) : 0);
        ctx.lineTo(radius*cos(a), radius*sin(a));
      }
      ctx.globalAlpha = alpha * (i%6 === 0 ? .33 : .74);
      ctx.fillStyle = i%3 ? '#fff' : '#b9c3cd';
      ctx.fill();
    }
  }

  return (t: number) => {
    const center = smooth(.02,.36,t);
    const birth = smooth(0,.2,t);
    const rush = smooth(.22,.73,t);
    const travel = 5.2 * smooth(.23,1.04,t);
    const exit = smooth(.84,.99,t);
    const radius = unit * (.016 + .984*birth) * pow(2,travel);
    const x = (origin.left+origin.width/2)*(1-center) + w/2*center;
    const y = (origin.top+origin.height/2)*(1-center) + h/2*center;
    ctx.clearRect(0,0,w,h);
    ctx.save();
    ctx.translate(x,y);
    ctx.fillStyle = '#08090b';
    ctx.globalAlpha = smooth(.01,.28,t);
    ctx.fillRect(-x,-y,w,h);

    ctx.save();
    ctx.rotate(-.12*(1-rush));
    ctx.scale(1,.05+.77*smooth(.03,.23,t)+.18*rush);
    if (radius < far*1.5) {
      ctx.globalAlpha = 1;
      const disk = ctx.createRadialGradient(0,0,0,0,0,radius*1.48);
      disk.addColorStop(0,'#020304');
      disk.addColorStop(.52,'#08090b');
      disk.addColorStop(.64,'#34383e');
      disk.addColorStop(.674,'#fff');
      disk.addColorStop(.684,'#aab1bc');
      disk.addColorStop(.72,'rgba(184,197,210,.25)');
      disk.addColorStop(1,'rgba(180,195,210,0)');
      ctx.fillStyle = disk;
      ctx.fillRect(-far,-far,far*2,far*2);
    }
    ctx.globalCompositeOperation = 'lighter';
    for (let i=0; i<11; i++) {
      const r = radius * pow(.5,i);
      if (r < 5 || r > far) continue;
      const fade = min(1,r/(unit*.5)) * (1-smooth(.83,.96,t));
      ctx.save();
      if (i) {
        const offset = min(unit*.072,r*.2)*rush;
        ctx.translate(offset*sin(i*1.8+t*6),offset*cos(i*1.8+t*6));
      }
      rim(r,t*5+i*2,fade*(i ? .47 : 1),i===0);
      ctx.restore();
    }
    // Glints orbit the aperture until the camera clears the rim.
    if (radius < far) {
      for (let i=0; i<52; i++) {
        const a = i*2.4+t*1.8;
        const r = radius*(1+.14*sin(i*43));
        star(r*cos(a),r*sin(a), (3+unit*.053*pow(cos(i*21),6))*birth,
          birth * (.5+.5*sin(i+t*34)));
      }
    }
    ctx.restore();

    ctx.globalCompositeOperation = 'lighter';
    const visible = smooth(.045,.22,t)*(1-exit);
    for (const ray of rays) {
      const depth = (ray.depth+travel*.19+t*.06)%1;
      const d = unit*.055 * pow(far/(unit*.055),depth);
      const a = ray.angle + ray.spin*t*.36;
      const px = d*cos(a), py = d*sin(a);
      if (Math.abs(px)>w || Math.abs(py)>h) continue;
      const intensity = visible * smooth(0,.28,depth)* (1-smooth(.91,1,depth));
      const length = 1.4 + d * rush * (.12+ray.weight*.92);
      const thickness = .45+ray.weight*(1+d*.004);
      ctx.globalAlpha = intensity * (.28+ray.weight*.72);
      ctx.fillStyle = '#eff5ff';
      ctx.beginPath();
      ctx.moveTo(px,py);
      ctx.lineTo(px+length*cos(a)-thickness*sin(a), py+length*sin(a)+thickness*cos(a));
      ctx.lineTo(px+length*cos(a)+thickness*sin(a), py+length*sin(a)-thickness*cos(a));
      ctx.fill();
      if (ray.weight>.91) star(px,py,3+depth*8,intensity*(.54+.46*sin(a*10+t*29)));
    }

    const pulse = sin(Math.PI*smooth(0,.2,t));
    const light = smooth(.65,.92,t);
    ctx.globalAlpha = 1;
    halo(0,0,unit*(.23+light*.93)+exit*far, .26+light*.74);
    ctx.save();
    ctx.scale(1,.024+exit*.14);
    halo(0,0,unit*(pulse*2.4+light*3),min(1,pulse+light));
    ctx.restore();
    star(0,0,unit*(pulse*.13+light*.34),min(1,pulse+light));
    ctx.restore();
    ctx.globalAlpha = exit;
    ctx.fillStyle = '#f8f9fa';
    ctx.fillRect(0,0,w,h);
    ctx.globalAlpha = 1;
  };
}

let active = false;
let forwarding = false;
link.addEventListener('click', event => {
  if (forwarding || event.defaultPrevented || event.button !== 0 ||
      event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  if (active) { event.preventDefault(); return; }
  if (reduced.matches) return;

  const canvas = document.createElement('canvas');
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const w = innerWidth, h = innerHeight;
  const ratio = min(devicePixelRatio,1.75,Math.sqrt(2200000/(w*h)));
  canvas.width = Math.round(w*ratio);
  canvas.height = Math.round(h*ratio);
  ctx.scale(ratio,ratio);
  const draw = drawFlight(ctx,w,h,link.getBoundingClientRect());
  event.preventDefault();
  active = true;
  canvas.setAttribute('aria-hidden','true');
  canvas.style.cssText = 'position:fixed;inset:0;width:100%;height:100%;z-index:1000;touch-action:none;cursor:progress';
  document.body.append(canvas);
  const logo = link.querySelector<HTMLElement>('.company-logo')!;
  const pull = logo.animate([
    {transform:'scale(1)', opacity:1},
    {transform:'scale(.95,.8)', opacity:1, offset:.25},
    {transform:'scale(.12,.01)', opacity:0}
  ], {duration:flightMs*.135, fill:'forwards', easing:'ease-in-out'});
  const waiting = logo.cloneNode(false) as HTMLElement;
  waiting.style.cssText = 'position:fixed;top:50%;left:50%;transform:translate(-50%,-50%);width:min(38vw,180px);z-index:1001;pointer-events:none';
  const start = performance.now();
  let frame = 0;
  let timer = 0;

  function clear() {
    active = false;
    cancelAnimationFrame(frame);
    clearTimeout(timer);
    canvas.remove();
    waiting.remove();
    pull.cancel();
    window.removeEventListener('pagehide',clear);
    window.removeEventListener('keydown',key);
    window.removeEventListener('wheel',block);
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') clear();
    else if (['Tab',' ','PageDown','PageUp','ArrowUp','ArrowDown','Home','End'].includes(e.key)) e.preventDefault();
  }
  function block(e: WheelEvent) { if (!e.ctrlKey) e.preventDefault(); }
  function forward() {
    cancelAnimationFrame(frame);
    clearTimeout(timer);
    ctx!.fillStyle = '#f8f9fa';
    ctx!.fillRect(0,0,w,h);
    document.body.append(waiting);
    waiting.animate([{opacity:0},{opacity:1}], {delay:250,duration:250,fill:'backwards'});
    forwarding = true;
    link.click();
    forwarding = false;
    timer = window.setTimeout(clear,3500);
  }
  function animate(now: number) {
    const t = min(1,max(0,(now-start)/flightMs));
    if (t >= 1 || reduced.matches) return forward();
    draw(t);
    frame = requestAnimationFrame(animate);
  }
  window.addEventListener('pagehide',clear);
  window.addEventListener('keydown',key);
  window.addEventListener('wheel',block,{passive:false});
  timer = window.setTimeout(forward,flightMs + 650);
  frame = requestAnimationFrame(animate);
});
