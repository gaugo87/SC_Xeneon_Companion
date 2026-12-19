// Offline ship renderer. Each input record contains 9 float32 vertex coordinates, kind and material.
const fs = require('fs'),
  zlib = require('zlib');
const bytes = fs.readFileSync(process.argv[6] === '-' ? 0 : process.argv[6]),
  ts = new Float32Array(bytes.buffer, bytes.byteOffset, bytes.length / 4);
const {
  abs,
  sqrt,
  floor,
  ceil,
  exp,
  min,
  max,
  cos,
  sin,
  PI,
  pow
} = Math;
const dim = Number(process.argv[2] || 840),
  angled = process.argv[3] == 'persp',
  S = Number(process.argv[4] || 2);
const width = dim,
  height = Math.round(dim * (angled ? .66 : .94)),
  W = width * S,
  H = height * S,
  N = W * H;
const a = angled ? 2.36 : 0,
  v = angled ? .86 : 0,
  ca = cos(a),
  sa = sin(a),
  cv = cos(v),
  sv = sin(v);
// Project all vertices into an orthographic frame.
let xmin = Infinity,
  xmax = -Infinity,
  ymin = Infinity,
  ymax = -Infinity;
for (let i = 0; i < ts.length; i += 11) {
  for (let k = i; k < i + 9; k += 3) {
    let x = ts[k],
      y = ts[k + 1],
      z = ts[k + 2],
      x0 = x * ca + y * sa,
      f = -x * sa + y * ca,
      y0 = f * cv + z * sv,
      z0 = z * cv - f * sv;
    ts[k] = x0;
    ts[k + 1] = -y0;
    ts[k + 2] = z0;
    xmin = min(xmin, x0);
    xmax = max(xmax, x0);
    ymin = min(ymin, -y0);
    ymax = max(ymax, -y0)
  }
}
const scl = .9 * min(W / (xmax - xmin), H / (ymax - ymin)),
  cx = W * .5 - scl * (xmin + xmax) * .5,
  cy = H * .5 - scl * (ymin + ymax) * .5;

// Rasterize triangles into a depth buffer and normals.
const buf = new Float32Array(N).fill(-100),
  nx = new Float32Array(N),
  ny = new Float32Array(N),
  nz = new Float32Array(N),
  kind = new Uint8Array(N),
  mt = new Uint8Array(N);
for (let i = 0; i < ts.length; i += 11) {
  let ax = ts[i] * scl + cx,
    ay = ts[i + 1] * scl + cy,
    az = ts[i + 2],
    bx = ts[i + 3] * scl + cx,
    by = ts[i + 4] * scl + cy,
    bz = ts[i + 5],
    dx = ts[i + 6] * scl + cx,
    dy = ts[i + 7] * scl + cy,
    dz = ts[i + 8];
  let ux = bx - ax,
    uy = by - ay,
    uz = bz - az,
    vx = dx - ax,
    vy = dy - ay,
    vz = dz - az;
  let det = ux * vy - uy * vx;
  if (abs(det) < .00001) continue;
  let x1 = ceil(min(ax, bx, dx)),
    x2 = floor(max(ax, bx, dx)),
    y1 = ceil(min(ay, by, dy)),
    y2 = floor(max(ay, by, dy));
  if (x1 > x2 || y1 > y2) continue;
  let xn = (uy * vz - uz * vy) * scl,
    yn = (uz * vx - ux * vz) * scl,
    zn = det;
  let il = (det < 0 ? -1 : 1) / sqrt(xn * xn + yn * yn + zn * zn);
  xn *= il;
  yn *= il;
  zn *= il;
  for (let y = y1; y <= y2; y++)
    for (let x = x1; x <= x2; x++) {
      let b = ((x - ax) * vy - (y - ay) * vx) / det,
        d = (ux * (y - ay) - uy * (x - ax)) / det;
      if (b < 0 || d < 0 || b + d > 1) continue;
      let p = y * W + x,
        z = az + b * uz + d * vz;
      if (z > buf[p]) {
        buf[p] = z;
        nx[p] = xn;
        ny[p] = yn;
        nz[p] = zn;
        kind[p] = ts[i + 9];
        mt[p] = ts[i + 10]
      }
    }
}
// Identify silhouette discontinuities for the two glow radii.
let aura = new Float32Array(N);
for (let p = W + 1; p < N - W - 1; p++) {
  if (buf[p] == -100) continue;
  let t = 0;
  for (let q of [p + 1, p - 1, p + W, p - W]) {
    if (buf[q] === -100) {
      t = 1;
      break
    }
    const d = nx[q] * nx[p] + ny[q] * ny[p] + nz[q] * nz[p];
    if (abs(buf[p] - buf[q]) > 4 / scl || d < .78) t = .23
  }
  aura[p] = t;
}

function blur(arr, rad) {
  let b = new Float32Array(N),
    d = 2 * rad + 1;
  for (let y = 0; y < H; y++) {
    let z = 0,
      j = y * W;
    for (let x = 0; x < W; x++) {
      z += (x + rad < W ? arr[j + x + rad] : 0) - (x - rad - 1 >= 0 ? arr[j + x - rad - 1] : 0);
      b[j + x] = z / d
    }
  }
  const sums = new Float32Array(W);
  for (let y = 0; y < H; y++)
    for (let x = 0; x < W; x++) {
      let i = x + y * W;
      sums[x] += (y + rad < H ? b[i + rad * W] : 0) - (y > rad ? b[i - (rad + 1) * W] : 0);
      arr[i] = sums[x] / d
    }
}
let soft = aura.slice();
blur(aura, Math.round(scl * .052));
blur(aura, Math.round(scl * .052));
blur(soft, Math.round(scl * .33));
blur(soft, Math.round(scl * .33));
// Downsample hologram shading in RGB.
let raw = Buffer.alloc((width * 3 + 1) * height),
  idx = 0;
const sat = x => min(1, max(0, x)),
  u8 = x => min(255, max(0, x + .5)) | 0;
const around = [1, -1, W, -W],
  occl = [];
for (let j of [0.075, .18, .46, 1.3])
  for (let t = 0; t < 6; t++) {
    let a = t * PI / 3 + 2 * j,
      dx = Math.round(cos(a) * j * scl),
      dy = Math.round(sin(a) * j * scl);
    occl.push([dy * W + dx, j]);
  }
for (let Y = 0; Y < height; Y++) {
  raw[idx++] = 0;
  for (let X = 0; X < width; X++) {
    let r = 0,
      g = 0,
      b = 0;
    for (let j = 0; j < S; j++)
      for (let i = 0; i < S; i++) {
        const x = X * S + i,
          y = Y * S + j,
          p = x + y * W,
          z = buf[p],
          u = (x - W / 2) / scl,
          v = (y - H / 2) / scl,
          dist = sqrt(u * u + v * v);
        const air = (aura[p] * .031 + soft[p] * .163) * scl;
        r += air * 4;
        g += air * 38;
        b += air * 72;
        if (z == -100) {
          let halo = exp(-dist * dist / 180),
            grid = (abs(u / 2 - Math.round(u / 2)) < .32 / scl || abs(v / 2 - Math.round(v / 2)) < .32 / scl) ? 1 : 0;
          let ring = (abs(dist - 12.6) * scl < .52 || abs(dist - 14.8) * scl < .45) ? 1 : 0;
          let l = grid * (.35 + .65 * halo) + ring;
          if (!angled) {
            const phi = Math.atan2(u, v),
              ar = Math.abs(phi) / (2 * PI);
            if (abs(dist - 14.15) < .40) {
              let tick = abs(ar * 180 - Math.round(ar * 180)) * 14.15 * .03491 * scl;
              if (abs(dist - 14.15) < .016 || (tick < .9 && dist < 14.11 && (dist > 13.96 || abs(ar * 12 - Math.round(ar * 12)) < .003))) l += 1.9;
            }
            if (abs(dist - 14.38) < .022 && Math.cos(phi * 8) > .80) l += 3;
            if (abs(u) < .015 || abs(v) < .015) l += 1.25;
          }
          r += 3 + 5 * halo + 2 * l;
          g += 9 + 20 * halo + 10 * l;
          b += 20 + 38 * halo + 15 * l;
          continue
        }
        let xx = nx[p],
          yy = ny[p],
          zz = nz[p],
          edge = 0,
          occ = 0;
        for (let k = 0; k < 4; k++) {
          let q = p + around[k],
            dz = abs(buf[q] - z);
          let angle = 1 - (nx[q] * xx + ny[q] * yy + nz[q] * zz);
          edge = max(edge, dz > 4 / scl ? 1 : sat((angle - .024) * 1.6) * .74)
        }
        for (let k = 0; k < occl.length; k++) {
          let q = p + occl[k][0],
            rad = occl[k][1],
            dd = buf[q] - z;
          if (dd > 0) occ += min(1, dd / rad)
        }
        occ = 1 - min(.8, occ * .052);
        let lam = sat(-.52 * xx - .78 * yy + .34 * zz),
          rim = pow(1 - zz, 2.4),
          spec = pow(sat(-xx * .27 - yy * .40 + zz * .875), 35);
        let s = (.105 + lam * .74 + spec * .38 + .42 * rim + .17 * (z + 3) / 6) * occ;
        if (!angled) s += .08 * exp(-abs(v + 4.8) * .9) + .03 * cos(u * .45);
        if (abs(u - Math.round(u)) * scl < .52 || abs(v - Math.round(v)) * scl < .52) s += .044;
        s *= .78 + .22 * ((mt[p] * 83) % 11) / 10;
        if (kind[p] == 4) s *= .6;
        let hl = edge * (.78 + .38 * occ);
        if (edge == 0 && (!angled || scl > 80)) {
          for (let q of [p + S, p - S, p + W * S, p - W * S]) {
            if (buf[q] == -100) {
              hl = .8;
              break
            }
            if (abs(buf[q] - z) > S * 6 / scl) hl = .25;
          }
        }
        let scan = .96 + .04 * cos(y / S * 3.14159);
        {
          r += s * 42 + hl * 130 + 2 + s * s * 54;
          g += s * 178 * scan + hl * 165 + 11;
          b += s * 280 * scan + hl * 150 + 32;
        }
      }
    raw[idx++] = u8(r / (S * S));
    raw[idx++] = u8(g / (S * S));
    raw[idx++] = u8(b / (S * S));
  }
}
// Emit a standalone, lossless PNG.
const num = x => {
  let b = Buffer.alloc(4);
  b.writeUInt32BE(x >>> 0);
  return b
};

function chunk(tag, body) {
  let b = Buffer.concat([Buffer.from(tag), body]);
  return Buffer.concat([num(body.length), b, num(zlib.crc32(b))]);
}
const png = Buffer.concat([Buffer.from('89504e470d0a1a0a', 'hex'), chunk('IHDR', Buffer.concat([num(width), num(height), Buffer.from([8, 2, 0, 0, 0])])), chunk('IDAT', zlib.deflateSync(raw)), chunk('IEND', Buffer.alloc(0))]);
fs.writeFileSync(process.argv[5], png)
