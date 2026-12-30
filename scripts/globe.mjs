import { geoOrthographic, geoPath, geoGraticule, geoContains } from 'd3-geo';
import { feature } from 'topojson-client';
import atlas from 'world-atlas/land-110m.json' with { type: 'json' };
import { writeFileSync } from 'node:fs';

// Orthographic map sampled along parallels. No map service or runtime dependency.
const projection = geoOrthographic().translate([384, 231]).scale(216).rotate([41, -29, -12]);
const land = feature(atlas, atlas.objects.land);
const path = geoPath(projection).digits(1);
let dots = '';
for (let lat = -55; lat < 90; lat += 1.08) {
  const step = 1.08 / Math.cos((lat * Math.PI) / 180);
  for (let lon = -180; lon < 180; lon += step) {
    const [x, y] = projection([lon, lat]);
    if (y > 245) continue;
    const pt = projection.invert([x, y]);
    if (
      !pt ||
      Math.abs(pt[1] - lat) > 0.01 ||
      Math.abs(pt[0] - lon) > 0.01 ||
      !geoContains(land, pt)
    )
      continue;
    dots += 'M' + x.toFixed(1) + ' ' + y.toFixed(1) + 'h.01';
  }
}
const grid = path(geoGraticule().step([15, 15])());
const nodes = [
  [205, 128],
  [297, 92],
  [468, 63],
  [517, 150],
  [350, 195],
  [420, 111],
  [578, 106],
];
const svg =
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 240" fill="none">' +
  '<defs><radialGradient id="o"><stop stop-color="#1743aa" stop-opacity=".18"/><stop offset=".64" stop-color="#0e347b" stop-opacity=".32"/><stop offset=".94" stop-color="#205abe" stop-opacity=".52"/><stop offset="1" stop-color="#4989ff" stop-opacity=".72"/></radialGradient>' +
  '<linearGradient id="d" x2=".36" y2="1"><stop stop-color="#91ddff"/><stop offset=".6" stop-color="#4d91f9"/><stop offset="1" stop-color="#175bdc"/></linearGradient>' +
  '<radialGradient id="p"><stop stop-color="white"/><stop offset=".23" stop-color="#52e8ff"/><stop offset="1" stop-color="#027dff" stop-opacity="0"/></radialGradient>' +
  '<filter id="glow" x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="7"/></filter></defs>' +
  '<g stroke="#6196ef" stroke-width=".5"><circle cx="384" cy="231" r="216" stroke-width="5" filter="url(#glow)"/><circle cx="384" cy="231" r="216" stroke="#68bfff" stroke-width="1.1" fill="url(#o)"/><circle cx="384" cy="231" r="239" stroke-opacity=".26" stroke-dasharray="2 4"/><circle cx="384" cy="231" r="265" stroke-opacity=".15"/><path d="' +
  grid +
  '" opacity=".38"/></g>' +
  '<path d="' +
  dots +
  '" stroke="url(#d)" stroke-width="1.85" stroke-linecap="round" opacity=".9"/>' +
  '<g stroke="#80d3ff" stroke-width=".95"><path d="M205 128Q218 40 297 92Q380 -14 468 63Q539 -18 578 106M297 92Q372 34 420 111Q474 48 517 150M350 195Q434 43 468 63" opacity=".86"/><path d="M20 222Q137 23 205 128Q320 23 350 195Q418 68 517 150Q660 -77 720 127M141 236Q207 36 297 92Q338 109 350 195M420 111Q450 40 578 106" opacity=".34"/></g>' +
  nodes
    .map(
      ([x, y]) =>
        '<g transform="translate(' +
        x +
        ' ' +
        y +
        ')"><circle r="15" fill="url(#p)" opacity=".9"/><circle r="8.5" stroke="#8deaff" stroke-opacity=".55" stroke-width=".7"/><circle r="3.5" fill="white"/></g>',
    )
    .join('') +
  '</svg>';
writeFileSync('public/globe.svg', svg);
