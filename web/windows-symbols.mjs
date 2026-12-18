// The signs of the Windows application, drawn here for the sizes and the weights of the Mac ones:
// the symbols of Apple may not leave its systems. Each drawing is centred on 0,0 and counts in
// hundredths of the text beside it: [width, height, drawing]. `.dim` is the second plane of a sign.
const line = (d, more = "") => `<path d="${d}"${more}/>`;
const fill = (d, more = "", plane = "") => `<path class="full${plane}" d="${d}"${more}/>`;
const box = (x, y, w, h, r, more = "") => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}"${more}/>`;
const dot = (x, y, r, more = "") => `<circle cx="${x}" cy="${y}" r="${r}"${more}/>`;
const full = ' class="full"', dim = ' class="dim"', fullDim = ' class="full dim"';

const star = "M0-51c3 0 5 2 6 5l11 31h33c6 0 8 6 3 10L26 14l10 31c2 6-3 9-8 6L0 31l-28 20c-5 3-10 0-8-6l10-31-27-19c-5-4-3-10 3-10h33l11-31c1-3 3-5 6-5Z";
const starLine = "M0-47 13-11h38L21 12l11 37L0 27l-32 22 11-37-30-23h38Z";
// Eight teeth around a wheel.
const wheel = (inner, outer) => Array.from({ length: 8 }, (_, tooth) => [[inner, -13.5], [outer, -9.5], [outer, 9.5], [inner, 13.5]]
  .map(([r, a]) => { const t = (tooth * 45 + a) * Math.PI / 180; return (r * Math.sin(t)).toFixed(1) + " " + (-r * Math.cos(t)).toFixed(1); }).join("L")).join("L");
const clockHands = line("M0-26V2h-20");
const spark = (x, y, r) => fill(`M${x} ${y - r}c${r * .12} ${r * .72} ${r * .28} ${r * .88} ${r} ${r}c${-r * .72} ${r * .12}${-r * .88} ${r * .28}${-r} ${r}c${-r * .12}${-r * .72}${-r * .28}${-r * .88}${-r}${-r}c${r * .72}${-r * .12} ${r * .88}${-r * .28} ${r}${-r}Z`.replace(/(\d)c/g, "$1 c"));
const books = box(-55, -39, 23, 88, 5) + line("M-32-25H-1M-32 49H4M-27-9h18M-27 33h18") + box(2, -50, 25, 99, 5) + line("M30-37l14-2c4 0 6 2 7 5l10 75c0 4-2 6-5 7l-13 1c-3 0-5-2-6-5Z");
const palette = line("M-5-45C-38-45-56-25-56 0s22 45 60 45c20 0 34-8 34-20 0-8-9-8-9-15 0-9 27-10 27-25C56-35 28-45-5-45Z") + dot(-33, 0, 7.5, full) + dot(-16, -18, 9.5, full) + dot(8, -24, 8, full) + dot(29, -19, 6.5, full) + dot(0, 15, 8.5);
const wave = line("M16-24a38 38 0 0 1 0 48M36-34a56 56 0 0 1 0 68", dim);
const speaker = "M-53-19h18c3 0 5-1 7-3L-6-41c4-3 8-2 8 3v76c0 5-4 6-8 3l-22-19c-2-2-4-3-7-3h-18c-5 0-7-2-7-6V-13c0-4 2-6 7-6Z";

export const symbols = {
  // The dock.
  live: [148, 115, box(-61, -48, 123, 80, 11, full) + fill("M-25 40.500h50a4 4 0 0 1 0 8h-50a4 4 0 0 1 0-8Z")],
  movie: [141, 107, fill("M-48-45h96a10 10 0 0 1 10 10v70a10 10 0 0 1-10 10h-96a10 10 0 0 1-10-10v-70a10 10 0 0 1 10-10Z" +
    [-31, -15.5, 0, 15.5, 31].map(y => [-45.5, 45.500].map(x => `M${x - 3} ${y - 5.5}h6a2.500 2.500 0 0 1 2.500 2.500v6a2.500 2.500 0 0 1-2.500 2.500h-6a2.500 2.500 0 0 1-2.500-2.500v-6a2.500 2.500 0 0 1 2.500-2.500Z`).join("")).join("") +
    "M-30.500-3.500h61a3.500 3.500 0 0 1 0 7h-61a3.500 3.500 0 0 1 0-7Z", ' fill-rule="evenodd"')],
  series: [125, 136, fill("M-5-46a11 11 0 0 1 10 0L47-22c4 2 4 7 0 9L5 12a11 11 0 0 1-10 0L-47-13c-4-2-4-7 0-9Z") +
    line("M-47 5.500-5 30a11 11 0 0 0 10 0L47 5.500M-47 28-5 52a11 11 0 0 0 10 0L47 28", ' class="dim" stroke-width="8"')],
  search: [119, 115, dot(-9, -9, 35) + line("M17 17 44 44")],
  star: [129, 122, fill(star)],
  staroutline: [129, 122, line(starLine)],
  gear: [119, 120, fill("M" + wheel(35, 47) + "ZM0-17a17 17 0 1 0 .01 0Z", ' fill-rule="evenodd"') + line("M" + wheel(35, 47) + "Z", ' stroke-width="6"')],
  gearoutline: [122, 122, line("M" + wheel(34, 47) + "Z") + dot(0, 0, 15)],
  // The column and the line above the catalogue.
  back: [79, 107, line("M14-38-24 0l38 38")],
  next: [79, 107, line("M-14-38 24 0l-38 38")],
  up: [113, 69, line("M-38 19 0-19l38 38")],
  down: [113, 69, line("M-38-19 0 19l38-38")],
  updown: [96, 119, line("M-28-18 0-43l28 25M-28 18 0 43l28-25")],
  home: [149, 125, fill("M-45 4 0-31 45 4v38a11 11 0 0 1-11 11h-68a11 11 0 0 1-11-11Zm31 10v26a3 3 0 0 0 3 3H11a3 3 0 0 0 3-3V14a3 3 0 0 0-3-3H-11a3 3 0 0 0-3 3Z", ' fill-rule="evenodd"') +
    line("M-56-2-8-43a12 12 0 0 1 16 0L56-2", ' stroke-width="12"') + fill("M31-43a3 3 0 0 1 3-3h10a3 3 0 0 1 3 3v31L31-26Z")],
  layout: [142, 111, box(-53, -40, 106, 80, 14) + line("M-11-40v80M-36-21h8M-36-7h8M-36 7h8")],
  bubble: [136, 122, line("M-33-45h66a17 17 0 0 1 17 17V9a17 17 0 0 1-17 17H4L-20 46V26h-13A17 17 0 0 1-50 9v-37a17 17 0 0 1 17-17Z", dim) + line("M-15 11 0-27l15 38M-9-1H9")],
  globe: [117, 117, dot(0, 0, 45) + line("M-45 0h90M0-45v90M-37-25c22 10 52 10 74 0M-37 25c22-10 52-10 74 0M0-45c-30 22-30 68 0 90 30-22 30-68 0-90Z")],
  grid: [115, 107, box(-41, -41, 34, 34, 5) + box(8, -41, 34, 34, 5) + box(-41, 8, 34, 34, 5) + box(8, 8, 34, 34, 5)],
  history: [119, 117, line("M-37 24A44 44 0 1 0-42-13", dim) + fill("M-58-9h28c2 0 3 2 2 4l-13 17c-1 2-4 2-5 0l-14-17c-1-2 0-4 2-4Z", "", " dim") + line("M1-25V1l12 18")],
  clock: [117, 117, dot(0, 0, 45, dim) + clockHands],
  folder: [136, 107, line("M-52-31a9 9 0 0 1 9-9h17c6 0 9 1 12 4l4 4c2 2 4 3 8 3h45a9 9 0 0 1 9 9v51a9 9 0 0 1-9 9h-86a9 9 0 0 1-9-9ZM-38-16h77")],
  folderfull: [136, 107, fill("M-56-17v-17a11 11 0 0 1 11-11h17c7 0 10 1 14 5l4 4c2 2 4 3 8 3h47a11 11 0 0 1 11 11v5h-5v-2a5 5 0 0 0-5-5h-88a5 5 0 0 0-5 5v2Zm0 7H56v44a11 11 0 0 1-11 11h-90a11 11 0 0 1-11-11Z")],
  plus: [106, 98, line("M0-36v72M-36 0h72")],
  minus: [108, 30, line("M-37 0h74")],
  check: [116, 104, line("M-38 2-11 33 38-36")],
  guide: [152, 119, [-39, -20, 20, 39].map(y => dot(-57, y, 5.500, fullDim)).join("") + line("M-38-13v-14a14 14 0 0 1 14-14h62a14 14 0 0 1 14 14v14M-38 13v14a14 14 0 0 0 14 14h62a14 14 0 0 0 14-14V13", ' class="dim" stroke-linecap="butt"') + dot(-57, 0, 7, full) + line("M-57 0H57")],
  direction: [144, 115, line("M-29 42v-84M-54-18l25-24 25 24") + line("M29-42v84M4 18l25 24 25-24", dim)],
  across: [122, 136, line("M43-28h-86M-18-53-43-28l25 25") + line("M-43 28h86M18 3l25 25-25 25", dim)],
  refresh: [105, 124, line("M39 8A39 39 0 1 1 18-27M0-48l20 21L-1-7")],
  restart: [104, 122, line("M-39 8a39 39 0 1 0 21-35M1-48-20-27 1-6")],
  list: [124, 76, line("M-46-25h92M-35 0h70M-25 25h50")],
  text: [124, 102, line("M-46-38h92M-46-13H9M-46 13h92M-46 38H9")],
  bullets: [124, 89, [-29, 0, 29].map(y => dot(-44, y, 6, full) + line(`M-21 ${y}h66`, dim)).join("")],
  liststar: [124, 97, [-29, 0, 29].map(y => fill(`M-39 ${y - 11}l3 7.500h8l-6.500 4.800 2.500 7.700-7-4.700-7 4.700 2.500-7.700-6.500-4.800h8Z`) + line(`M-16 ${y}h61`, dim)).join("")],
  filter: [124, 100, line("M-45-29H6M28-29h18M-45 0h15M-8 0h54M-45 29H6M28 29h18") + box(6, -38, 22, 18, 9) + box(-29, -9, 22, 18, 9) + box(6, 20, 22, 18, 9)],
  close: [103, 96, line("M-34-34 34 34M34-34-34 34")],
  ellipsis: [111, 38, [-36, 0, 36].map(x => dot(x, 0, 10, full)).join("")],
  // The sheets of the titles.
  calendar: [123, 107, box(-45, -40, 90, 80, 11) + fill("M-45-30a11 11 0 0 1 11-11h68a11 11 0 0 1 11 11v11h-90Z") + [[-9, -9], [8, -9], [25, -9], [-26, 7], [-9, 7], [8, 7], [25, 7], [-26, 23], [-9, 23], [8, 23]].map(([x, y]) => box(x - 3.500, y - 3.500, 7, 7, 1.500, full)).join("")],
  play: [88, 99, fill("M-32-35c0-6 5-8 10-5L39-5c5 3 5 7 0 10l-61 35c-5 3-10 1-10-5Z")],
  checked: [117, 117, dot(0, 0, 45, dim) + line("M-17 4-4 19 19-18")],
  checkedfull: [117, 117, dot(0, 0, 49, ' class="full third"') + line("M-19 4-5 20 20-19")],
  books: [150, 128, books],
  playbox: [141, 110, box(-53, -40, 106, 80, 12, dim) + fill("M-15-16c0-4 4-6 7-4L20-4c4 2 4 6 0 8L-8 20c-3 2-7 0-7-4Z")],
  playstack: [127, 103, line("M-36 24h-9a12 12 0 0 1-12-12v-45a12 12 0 0 1 12-12h66a12 12 0 0 1 12 12v7", ' stroke-linecap="butt"') + box(-33, -23, 90, 68, 12) + fill("M1-5c0-3 2-4 5-3l28 16c3 2 3 4 0 6L6 30c-3 1-5 0-5-3Z")],
  eye: [155, 103, line("M-62 0C-44-24-22-36 0-36S44-24 62 0C44 24 22 36 0 36S-44 24-62 0Z") + `<path class="full" fill-rule="evenodd" d="M0-23a23 23 0 1 0 .01 0ZM0-7a7 7 0 1 1-.01 0Z"/>`],
  info: [117, 117, dot(0, 0, 45, dim) + dot(-1, -23, 6.500, full) + line("M-10-5H2v29M-13 24h27")],
  // The player.
  pause: [85, 98, box(-33, -43, 27, 86, 5, full) + box(6, -43, 27, 86, 5, full)],
  earlier: [117, 127, line("M-26-31A45 45 0 1 0 26-31", dim) + fill("M8-53v29c0 3-2 3-4 2L-15-35c-2-2-2-4 0-5L4-55c2-1 4 0 4 2Z", "", " dim") + `<text y="23">15</text>`],
  later: [117, 127, line("M26-31A45 45 0 1 1-26-31", dim) + fill("M-8-53v29c0 3 2 3 4 2l19-13c2-2 2-4 0-5L-4-55c-2-1-4 0-4 2Z", "", " dim") + `<text y="23">15</text>`],
  back15: [117, 127, line("M-26-31A45 45 0 1 0 26-31") + fill("M8-53v29c0 3-2 3-4 2L-15-35c-2-2-2-4 0-5L4-55c2-1 4 0 4 2Z")],
  ahead15: [117, 127, line("M26-31A45 45 0 1 1-26-31") + fill("M-8-53v29c0 3 2 3 4 2l19-13c2-2 2-4 0-5L-4-55c-2-1-4 0-4 2Z")],
  following: [116, 92, fill("M-46-30c0-6 5-8 10-5L18-5c5 3 5 7 0 10l-54 30c-5 3-10 1-10-5Z") + box(22, -36, 24, 72, 5, full)],
  previous: [116, 92, fill("M46-30c0-6-5-8-10-5L-18-5c-5 3-5 7 0 10l54 30c5 3 10 1 10-5Z") + box(-46, -36, 24, 72, 5, full)],
  captions: [133, 118, line("M-33-45h66a17 17 0 0 1 17 17V9a17 17 0 0 1-17 17H4L-20 46V26h-13A17 17 0 0 1-50 9v-37a17 17 0 0 1 17-17Z", dim) + line("M-31-7h22M6-7h25M-31 6h6M-12 6h24M25 6h6", ' stroke-width="6"')],
  audio: [148, 106, line(speaker, ' stroke-width="9"') + wave],
  loud: [139, 104, fill(speaker) + wave],
  mute: [139, 118, fill(speaker) + line("M-52-50 46 48")],
  onair: [152, 104, dot(0, 0, 9, full) + line("M-20-21a30 30 0 0 0 0 42M20-21a30 30 0 0 1 0 42M-41-38a56 56 0 0 0 0 76M41-38a56 56 0 0 1 0 76")],
  stack: [114, 135, box(-43, -22, 86, 70, 13) + line("M-33-40h66M-24-57h48", ' stroke-width="7.5"')],
  captionsfull: [133, 118, fill("M-35-50h70a19 19 0 0 1 19 19V10a19 19 0 0 1-19 19H6L-17 48c-3 3-7 1-7-3V29h-11A19 19 0 0 1-54 10v-41a19 19 0 0 1 19-19Z") + `<path d="M-31-16h22M4-16h27M-31 1h6M-12 1h24M25 1h6" stroke="#000" stroke-width="6" opacity=".75"/>`],
  circle: [117, 117, dot(0, 0, 45)],
  expand: [119, 119, line("M-6-6-42-42M-42-12v-30h30M6 6l36 36M42 12v30H12")],
  contract: [119, 119, line("M-42-42-8-8M-8-38v30h-30M42 42 8 8M8 38V8h30")],
  remote: [116, 92, fill("M-46-30c0-6 5-8 10-5L8-5c5 3 5 7 0 10l-44 30c-5 3-10 1-10-5Z") + line("M24-31v62M43-31v62")],
  // The settings.
  server: [114, 143, box(-39, -27, 78, 76, 10) + fill("M-33-41a8 8 0 0 1 7-6h52a8 8 0 0 1 7 6c1 2-1 4-3 4h-60c-2 0-4-2-3-4ZM-24-57a7 7 0 0 1 6-5h36a7 7 0 0 1 6 5c1 2-1 4-3 4h-42c-2 0-4-2-3-4Z")],
  image: [141, 120, palette],
  palette: [141, 120, palette],
  knob: [119, 119, `<path class="full" fill-rule="evenodd" d="M0-25a25 25 0 1 0 .01 0ZM-3.5-22h7v16h-7Z"/>` + Array.from({ length: 9 }, (_, n) => { const a = (n * 33.75 - 135) * Math.PI / 180, x = Math.sin(a), y = -Math.cos(a);
    return line(`M${(x * 38).toFixed(1)} ${(y * 38).toFixed(1)}L${(x * 47).toFixed(1)} ${(y * 47).toFixed(1)}`); }).join("")],
  pencil: [109, 109, line("M-40 41l5-19L19-32c4-4 9-4 13 0l1 1c4 4 4 9 0 13l-54 54ZM9-22 23-8")],
  sliders: [124, 102, line("M-47-30h14M-9-30h56M-47 0h56M33 0h14M-47 30h14M-9 30h56") + [[-21, -30], [21, 0], [-21, 30]].map(([x, y]) => dot(x, y, 10)).join("")],
  hare: [158, 121, fill("M-60 30c-9-2-12-13-4-18 2-19 18-31 39-31 11 0 20 4 28 9 2-6 6-11 11-14L-6-41c-5-3-4-9 2-9 14 1 28 10 37 20 2-8-3-13-6-19-2-5 3-8 7-5 12 8 18 20 17 32 11 3 18 12 18 21 0 8-7 11-15 11H42c-4 7-10 12-17 15l11 4c7 3 5 11-2 11H9c-6 0-9-5-8-10-11 1-21-1-30-5l-9 13c-3 4-9 4-12 1-4-4-3-9 0-12l6-9c-6-1-12-4-16-8Z") + `<circle cx="46" cy="-9" r="4.5" fill="#1b1b1f" stroke="none"/>`],
  dial: [119, 119, dot(0, 0, 45, dim) + [[0, -27], [-19, -19], [-27, 0], [-19, 19], [19, 19], [27, 0]].map(([x, y]) => dot(x, y, 5, full)).join("") + fill("M20-22c2-1 4 1 3 3L7 8A9 9 0 1 1-6-6Z")],
  dockbar: [141, 110, box(-53, -40, 106, 80, 13, dim) + box(-36, 13, 72, 16, 4, full)],
  keyboard: [151, 98, box(-58, -34, 116, 68, 10) + [-15, 0].map(y => [-40, -24, -8, 8, 23, 38].map(x => box(x - 4.500, y - 4.500, 9, 9, 1.500, full)).join("")).join("") + box(-44.500, 11, 9, 9, 1.500, full) + box(-28, 11, 56, 9, 2, full) + box(33.500, 11, 9, 9, 1.500, full)],
  wifi: [132, 99, line("M-49-14a70 70 0 0 1 98 0M-28 7a40 40 0 0 1 56 0") + fill("M-15 26a22 22 0 0 1 30 0c1 1 1 2 0 3L2 40c-1 1-3 1-4 0l-13-11c-1-1-1-2 0-3Z")],
  pulse: [120, 122, line("M-45 4h23l10-50L4 46 18-22 26 4h19", ' stroke-width="9"')],
  file: [110, 124, line("M-27-47H2L37-13v48a12 12 0 0 1-12 12h-52a12 12 0 0 1-12-12v-70a12 12 0 0 1 12-12ZM2-46v26a8 8 0 0 0 8 8h26M-17 10h34M-17 26h34")],
  person: [119, 119, dot(0, 0, 45) + fill("M0-28c10 0 16 8 16 18S9 8 0 8s-16-8-16-18 6-18 16-18ZM-28 33c4-12 16-17 28-17s24 5 28 17A44 44 0 0 1-28 33Z")],
  shield: [107, 116, line("M0-45c12 8 24 12 37 14v29c0 22-14 36-37 46-23-10-37-24-37-46v-29c13-2 25-6 37-14Z", dim) + box(-18, -7, 36, 29, 5, full) + line("M-10-8v-9a10 10 0 0 1 20 0v9", ' stroke-width="6"')],
  trash: [113, 129, line("M-44-31h88M-34-31l5 73a8 8 0 0 0 8 8h42a8 8 0 0 0 8-8l5-73M-17-32v-10a8 8 0 0 1 8-8H9a8 8 0 0 1 8 8v10M0-14v46M-17-14l2 46M17-14l-2 46", ' stroke-width="8"')],
  link: [129, 130, line("M-8 12a21 21 0 0 1-1-29l19-20a21 21 0 0 1 31 29L31 3M8-12A21 21 0 0 1 9 17l-19 20a21 21 0 0 1-31-29l10-11")],
  wand: [124, 118, line("M-28-25 40 43", ' stroke-width="14"') + `<g class="dim">${spark(21, -30, 20)}${spark(-39, 15, 14)}${spark(-21, 35, 9)}</g>`],
  bolt: [100, 135, line("M13-50-31 12H-4L-14 50 32-11H4Z")],
  sparkle: [113, 130, spark(7, 17, 39) + spark(-27, -18, 19) + spark(-3, -44, 12)],
  flux: [148, 115, fill("M-50-48H51a11 11 0 0 1 11 11v58a11 11 0 0 1-11 11H-50a11 11 0 0 1-11-11v-58a11 11 0 0 1 11-11Zm35 20v40L23-8ZM-25 40.500h50a4 4 0 0 1 0 8h-50a4 4 0 0 1 0-8Z", ' fill-rule="evenodd"')],
  picture: [141, 110, box(-53, -40, 106, 80, 11) + dot(-20, -10, 12, full) + fill("M-48 24c10-6 18-16 25-16 6 0 10 10 15 10 9 0 16-20 26-20 8 0 18 12 30 20v17a10 10 0 0 1-10 10h-76a10 10 0 0 1-10-10Z")],
  // The dock: its outlines, the rows of its folders and what a folder may wear.
  tvline: [148, 115, box(-57, -44, 115, 72, 10, ' fill="currentColor" fill-opacity=".36"') + line("M-23 44.500h46")],
  filmline: [141, 107, box(-54, -41, 108, 82, 10) + line("M-34-40v80M34-40v80M-34 0h68M-53-21h18M-53 0h18M-53 21h18M35-21h18M35 0h18M35 21h18", ' stroke-width="7"')],
  stackline: [125, 136, line("M-4-43a9 9 0 0 1 8 0L46-21c4 2 4 6 0 8L4 9a9 9 0 0 1-8 0L-46-13c-4-2-4-6 0-8ZM-49 5-4 29a9 9 0 0 0 8 0L49 5M-49 25-4 49a9 9 0 0 0 8 0L49 25")],
  starbox: [117, 117, box(-49, -49, 98, 98, 14, ' class="full third"') + `<g transform="translate(0 1) scale(.56)">${fill(star)}</g>`],
  outbox: [117, 117, box(-49, -49, 98, 98, 14, ' class="full third"') + line("M-20 20 18-18M-13-21h34v34")],
  upcircle: [117, 117, dot(0, 0, 49, ' class="full third"') + line("M-21 10 0-11 21 10")],
  heart: [121, 110, fill("M0 45C-34 23-51 3-51-18c0-16 12-28 27-28C-13-46-5-40 0-31c5-9 13-15 24-15 15 0 27 12 27 28C51 3 34 23 0 45Z")],
  popcorn: [110, 132, fill("M-38-22c-11-4-12-20 0-23 1-12 17-15 23-7 5-8 22-8 26 1 8-6 22 0 21 12 11 2 12 15 2 18Z", "", " dim") + fill("M-38-15H38L30 47c-1 5-4 8-9 8h-42c-5 0-8-3-9-8Zm21 8 4 54H-3l-2-54Zm22 0-2 54h10l4-54Z", ' fill-rule="evenodd"')],
  masks: [150, 124, fill("M6-28c18 5 32 5 48 0 6-2 9 1 8 7-4 34-14 54-31 54C15 33 2 12-1-21c-1-6 1-9 7-7ZM13-4c4-5 10-5 14-1M36-5c4-5 10-5 14-1M18 12c8 7 18 7 26-1", "", " dim") + fill("M-58-48c20 5 36 5 54 0 5-1 8 1 7 7-4 37-14 59-34 59S-61-4-65-41c-1-6 2-8 7-7Z") + `<path d="M-49-22c4-5 10-5 14-1M-25-23c4-5 10-5 14-1M-45-5c8 11 20 11 28 0" stroke="#000" stroke-width="6" opacity=".7"/>`],
  flame: [98, 131, fill("M4-57c3 20 33 34 33 69 0 25-17 42-38 42S-38 38-38 15c0-15 7-27 16-37 2 8 5 13 11 16C-13-25-9-42 4-57ZM0 46c11 0 19-8 19-19C19 14 8 8 3-5-5 7-18 14-18 28-18 39-10 46 0 46Z", ' fill-rule="evenodd"')],
  moon: [125, 118, fill("M2-41c-31 7-49 32-43 58C-34 43-4 54 23 41 34 36 42 28 46 18-1 27-26-8 2-41Z") + spark(31, -34, 15) + spark(44, -5, 9)],
  sun: [130, 130, dot(0, 0, 23, full) + line(Array.from({ length: 8 }, (_, n) => { const a = n * Math.PI / 4; return `M${(39 * Math.cos(a)).toFixed(1)} ${(39 * Math.sin(a)).toFixed(1)}L${(50 * Math.cos(a)).toFixed(1)} ${(50 * Math.sin(a)).toFixed(1)}`; }).join(""))],
  smile: [117, 117, dot(0, 0, 49, full) + `<path d="M-19-13v-4M19-13v-4M-24 11c10 20 38 20 48 0" stroke="#000" stroke-width="8" opacity=".75"/>`],
  family: [119, 135, dot(-20, -45, 12, full) + fill("M-36-28h31c5 0 8 3 8 8v28H-5v39c0 9-13 9-13 0V17h-5v30c0 9-13 9-13 0V8h-8v-28c0-5 3-8 8-8Z") + dot(29, -8, 9, full) + fill("M19 5h20c4 0 6 3 6 7v15h-6v21c0 7-9 7-9 0V31h-3v17c0 7-9 7-9 0V27h-6V12c0-4 3-7 7-7Z")],
  gamepad: [150, 106, fill("M-32-35h64c22 0 33 38 33 58 0 16-17 19-25 7L28 16h-56l-12 14c-8 12-25 9-25-7 0-20 11-58 33-58Zm2 14v8h-8v9h8v8h9v-8h8v-9h-8v-8Zm50 4a6 6 0 1 0 .01 0ZM34-6a6 6 0 1 0 .01 0Z", ' fill-rule="evenodd"')],
  note: [90, 125, fill("M-14-38 30-50c4-1 6 1 6 5v19c0 3-1 4-4 5L-4-11v43c0 12-10 20-20 20-9 0-14-6-14-13 0-9 8-14 16-16 6-1 8-3 8-8v-46c0-4 0-6 0-7Z")],
  court: [141, 110, `<path class="full" fill-rule="evenodd" d="M-48-41h44v25a17 17 0 0 0 0 32v25h-44a6 6 0 0 1-6-6v-17h15v-36h-15v-17a6 6 0 0 1 6-6ZM48-41H4v25a17 17 0 0 1 0 32v25h44a6 6 0 0 0 6-6V18H39v-36h15v-17a6 6 0 0 0-6-6Z"/>`],
  trophy: [125, 127, fill("M-29-51h58c4 0 6 2 6 6l-1 8h14c5 0 7 2 7 7C55-11 44 3 24 6 19 13 13 18 6 20v15h10c7 0 12 5 12 12v5h-56v-5c0-7 5-12 12-12H-6V20c-7-2-13-7-18-14C-44 3-55-11-55-30c0-5 2-7 7-7h14l-1-8c0-4 2-6 6-6ZM-46-28c1 11 7 20 16 24-2-7-3-15-4-24Zm92 0H34c-1 9-2 17-4 24 9-4 15-13 16-24Z", ' fill-rule="evenodd"')],
  newspaper: [141, 112, fill("M-41-42h68a9 9 0 0 1 9 9v68c0 3 1 6 2 8h-79c-9 0-15-6-15-15v-55a15 15 0 0 1 15-15Zm8 15v22H-6v-22Zm36 1v7h23v-7Zm0 14v7h23v-7Zm-36 16v7h59v-7Zm0 15v7h59v-7Z", ' fill-rule="evenodd"') + fill("M43-22h8a6 6 0 0 1 6 6v46c0 9-14 9-14 0Z", "", " dim")],
  leaf: [124, 109, fill("M49-41C-6-44-46-28-46 8c0 11 4 20 10 27l-12 9c-5 4 1 11 6 7l13-11C14 57 56 27 49-41Zm-18 22C22 8-2 24-24 34c14-18 33-26 55-53Z", ' fill-rule="evenodd"')],
  paw: [117, 113, fill("M0-2c16 0 34 21 34 35 0 18-21 8-34 8S-34 51-34 33C-34 19-16-2 0-2Z") + [[-40, -6, 10, 14], [-17, -32, 11, 16], [17, -32, 11, 16], [40, -6, 10, 14]].map(([x, y, a, b]) => `<ellipse class="full" cx="${x}" cy="${y}" rx="${a}" ry="${b}"/>`).join("")],
  car: [137, 104, fill("M-34-41h68c6 0 9 3 11 9l7 21c6 3 9 8 9 15v31c0 5-3 8-8 8H41c-5 0-8-3-8-8v-4h-66v4c0 5-3 8-8 8h-12c-5 0-8-3-8-8V4c0-7 3-12 9-15l7-21c2-6 5-9 11-9Zm3 12-6 18h74l-6-18Zm-11 29a7 7 0 1 0 .01 0Zm84 0a7 7 0 1 0 .01 0Z", ' fill-rule="evenodd"')],
  plane: [131, 127, fill("M-9-50c7 0 11 4 14 10l19 33h23c7 0 13 3 13 8s-6 8-13 8H24L5 42c-3 6-7 10-14 10l8-43h-23l-9 13h-10l5-21-5-21h10l9 13H-1Z")],
  book: [141, 114, fill("M-4-32v73c-11-8-24-11-41-11-5 0-8-3-8-7v-58c0-4 2-7 7-7 17-1 31 2 42 10ZM4-32c11-8 25-11 42-10 5 0 7 3 7 7v58c0 4-3 7-8 7-17 0-30 3-41 11Z")],
  crown: [136, 110, fill("M-42 13-52-23c-1-5 4-8 8-5l20 13 18-27c3-4 9-4 12 0l18 27 20-13c4-3 9 0 8 5L42 13ZM-41 21h82v9c0 6-4 9-9 9h-64c-5 0-9-3-9-9Z")],
  warning: [123, 110, fill("M-8-40a9 9 0 0 1 16 0l41 70c4 7 0 15-8 15h-82c-8 0-12-8-8-15Z", "", " third") + line("M0-15V9") + dot(0, 25, 5.500, full)],
};
symbols.plusbox = symbols.plus;
// icon() of desktop.mjs takes these drawings when boot.js has loaded this file.
globalThis.dockSymbols = symbols;
