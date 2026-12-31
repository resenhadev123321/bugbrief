// A single low-resolution scene shared between panels. Only the fireflies animate.
(() => {
  const canvas = document.createElement("canvas");
  const width = canvas.width = 620, height = canvas.height = 96;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  let seed = 119;
  function random() {
    seed = seed * 16807 % 2147483647;
    return seed / 2147483647;
  }
  function rect(x, y, w = 1, h = 1) {
    ctx.fillRect(Math.round(x), Math.round(y), Math.round(w), Math.round(h));
  }
  const sky = ctx.createRadialGradient(452, 52, 12, 452, 50, 158);
  ["#ceff85", "#7bcf69", "#368660", "#17504c", "#102d33", "#101b24"]
    .forEach((color, i) => sky.addColorStop([0, .16, .34, .55, .78, 1][i], color));
  ctx.fillStyle = sky;
  rect(0, 0, width, height);
  for (let i = 0; i < 134; i++) {
    ctx.fillStyle = random() > .8 ? "#e7ffb9" : "#d7ffbd66";
    const x = random()*width, y = random()*50;
    rect(x,y);
    if (i % 17 === 0) { rect(x-1,y,3); rect(x,y-1,1,3); }
  }
  ctx.fillStyle = "#edffbd";
  for (let y = -16; y <= 16; y++) {
    const r = Math.round(Math.sqrt(16.4**2 - y*y));
    rect(452-r, 35+y, r*2+1);
  }
  for (let i = 0; i < 42; i++) {
    const x = 270 + random()*340, y = 6 + random()*42;
    ctx.fillStyle = random() > .5 ? "#d4ff931f" : "#0e3c4724";
    rect(x, y, random()*57, 1);
    rect(x+3, y-1, random()*24, 1);
  }
  function pine(x,y,h) {
    rect(x,y-h,1,h);
    for (let i=2; i<h*.92; i++) {
      const w = Math.floor(i*(.12 + random()*.13));
      rect(x-w, y-h+i, 2*w+1);
      if (w>1) rect(x-w+random()*2, y-h+i+1, w*2-1);
    }
  }
  function ridge(points, color, trees) {
    ctx.fillStyle = color;
    let noise = 0;
    for (let i=1; i<points.length; i++) {
      const [a,b] = points[i-1], [c,d] = points[i];
      for (let x=a; x<c; x++) {
        noise = .87*noise + (random()-.5)*2.4;
        const y = b+(d-b)*(x-a)/(c-a)+noise;
        rect(x,y,1,height);
        if (trees && random()<.34) pine(x,y+2,3+trees*random());
      }
    }
  }
  ridge([[0,42],[294,36],[332,48],[371,29],[405,51],[427,44],[460,57],[492,37],[509,44],[563,16],[620,47]],"#438b65",0);
  ridge([[0,40],[303,54],[342,30],[357,43],[370,39],[414,60],[431,56],[459,66],[493,53],[521,31],[540,40],[602,18],[620,29]],"#276653",0);
  ridge([[0,56],[315,46],[358,58],[375,53],[418,70],[459,73],[505,54],[533,60],[620,34]],"#154843",9);
  ridge([[0,66],[281,28],[328,58],[370,63],[406,77],[450,83],[505,68],[540,50],[567,54],[620,30]],"#103535",14);
  ridge([[0,58],[290,48],[355,70],[395,85],[440,92],[481,80],[529,63],[566,69],[620,34]],"#0a2528",20);
  // Lookout cabin and antenna on the east ridge.
  ctx.fillStyle = "#081c1e";
  rect(523,28,1,13);
  rect(514,39,21,8);
  rect(512,46,25,2);
  for(let i=0;i<6;i++) rect(511+2*i,39-i,27-4*i);
  for(let i=0;i<23;i++) {
    rect(516-i*.12,48+i,2); rect(531+i*.12,48+i,2);
    rect(517+i*.7,48+i,1); rect(532-i*.7,48+i,1);
  }
  ctx.fillStyle = "#e0ff83";
  for(let x=515;x<531;x+=4) rect(x,40,3,4);
  rect(523,27);
  ctx.fillStyle = "#123830";
  for (const [x,y] of [[412,26],[402,22],[419,19],[395,30]]) {
    rect(x-2,y,2); rect(x,y+1); rect(x+1,y,2);
  }
  ridge([[0,78],[291,62],[333,75],[370,91],[445,101],[500,94],[538,84],[567,68],[620,61]],"#081719",22);
  for(const [x,h] of [[284,83],[317,60],[344,48],[359,31],[381,23],[554,47],[568,67],[584,90],[609,106]]) pine(x,94,h);
  ctx.fillStyle = "#071213";
  for(const [x,h] of [[305,72],[330,52],[364,35],[539,33],[576,57],[594,86],[618,110]]) pine(x,98,h);

  const scene = document.createElement("div");
  scene.className = "landscape";
  scene.setAttribute("aria-hidden", "true");
  scene.appendChild(canvas);
  for(let i=0; i<18; i++) {
    const light = document.createElement("i");
    light.style.left = (27+random()*72)+"%";
    light.style.top = (12+random()*84)+"%";
    light.style.animationDelay = -random()*7+"s";
    scene.appendChild(light);
  }
  function mount() {
    const head = document.querySelector(".main > section:not(.hidden) .page-head, .hero, .report-head");
    if (head) head.prepend(scene);
  }
  mount();
  document.addEventListener("bugbrief:view", mount);
})();
