// True 3D Volumetric Minecraft Skin Renderer (WebGL + 3D Software Fallback)
(function (global) {
  "use strict";

  // Minimal 4x4 column-major matrix math
  function mat4Identity() {
    return new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
  }

  function mat4Multiply(a, b) {
    const out = new Float32Array(16);
    for (let c = 0; c < 4; c++) {
      const b0 = b[c * 4], b1 = b[c * 4 + 1], b2 = b[c * 4 + 2], b3 = b[c * 4 + 3];
      out[c * 4] = a[0] * b0 + a[4] * b1 + a[8] * b2 + a[12] * b3;
      out[c * 4 + 1] = a[1] * b0 + a[5] * b1 + a[9] * b2 + a[13] * b3;
      out[c * 4 + 2] = a[2] * b0 + a[6] * b1 + a[10] * b2 + a[14] * b3;
      out[c * 4 + 3] = a[3] * b0 + a[7] * b1 + a[11] * b2 + a[15] * b3;
    }
    return out;
  }

  function mat4Perspective(fovRad, aspect, near, far) {
    const f = 1.0 / Math.tan(fovRad / 2);
    const nf = 1 / (near - far);
    return new Float32Array([
      f / aspect, 0, 0, 0,
      0, f, 0, 0,
      0, 0, (far + near) * nf, -1,
      0, 0, 2 * far * near * nf, 0,
    ]);
  }

  function mat4Translate(m, x, y, z) {
    const t = mat4Identity();
    t[12] = x;
    t[13] = y;
    t[14] = z;
    return mat4Multiply(m, t);
  }

  function mat4RotateX(m, rad) {
    const c = Math.cos(rad), s = Math.sin(rad);
    const r = new Float32Array([1, 0, 0, 0, 0, c, s, 0, 0, -s, c, 0, 0, 0, 0, 1]);
    return mat4Multiply(m, r);
  }

  function mat4RotateY(m, rad) {
    const c = Math.cos(rad), s = Math.sin(rad);
    const r = new Float32Array([c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0, 0, 0, 0, 1]);
    return mat4Multiply(m, r);
  }

  function mat4RotateZ(m, rad) {
    const c = Math.cos(rad), s = Math.sin(rad);
    const r = new Float32Array([c, s, 0, 0, -s, c, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
    return mat4Multiply(m, r);
  }

  function mat3FromMat4(m) {
    return new Float32Array([
      m[0], m[1], m[2],
      m[4], m[5], m[6],
      m[8], m[9], m[10],
    ]);
  }

  // Exact Minecraft UV cuboid generator (1 unit = 1 pixel)
  function buildBoxGeometry(w, h, d, u, v, texW, texH, inflate = 0, flipX = false) {
    const hw = w / 2 + inflate;
    const hh = h / 2 + inflate;
    const hd = d / 2 + inflate;

    const positions = [];
    const normals = [];
    const uvs = [];
    const indices = [];
    let vertOffset = 0;

    function uvRect(px, py, pw, ph, mirrorU, flipV = false) {
      const eps = 0.015;
      const u0 = (px + eps) / texW;
      const u1 = (px + pw - eps) / texW;
      const v0 = (py + eps) / texH;
      const v1 = (py + ph - eps) / texH;
      const ua = mirrorU ? u1 : u0;
      const ub = mirrorU ? u0 : u1;
      const va = flipV ? v1 : v0;
      const vb = flipV ? v0 : v1;
      return [ua, va, ub, va, ub, vb, ua, vb];
    }

    function addFace(pts, nrm, uv) {
      for (let i = 0; i < 4; i++) {
        positions.push(pts[i][0], pts[i][1], pts[i][2]);
        normals.push(nrm[0], nrm[1], nrm[2]);
        uvs.push(uv[i * 2], uv[i * 2 + 1]);
      }
      indices.push(vertOffset, vertOffset + 1, vertOffset + 2, vertOffset, vertOffset + 2, vertOffset + 3);
      vertOffset += 4;
    }

    // Front (+Z)
    addFace(
      [[-hw, hh, hd], [hw, hh, hd], [hw, -hh, hd], [-hw, -hh, hd]],
      [0, 0, 1],
      uvRect(u + d, v + d, w, h, flipX, false)
    );
    // Back (-Z)
    addFace(
      [[hw, hh, -hd], [-hw, hh, -hd], [-hw, -hh, -hd], [hw, -hh, -hd]],
      [0, 0, -1],
      uvRect(u + d + w + d, v + d, w, h, flipX, false)
    );
    // Character's Right (-X in world when facing +Z) / Left (+X)
    const rightU = flipX ? u + d + w : u;
    const leftU = flipX ? u : u + d + w;
    addFace(
      [[-hw, hh, -hd], [-hw, hh, hd], [-hw, -hh, hd], [-hw, -hh, -hd]],
      [-1, 0, 0],
      uvRect(rightU, v + d, d, h, flipX, false)
    );
    addFace(
      [[hw, hh, hd], [hw, hh, -hd], [hw, -hh, -hd], [hw, -hh, hd]],
      [1, 0, 0],
      uvRect(leftU, v + d, d, h, flipX, false)
    );
    // Top (+Y): (-X,-Z)=TL, (+X,-Z)=TR, (+X,+Z)=BR (Front-Right/Left), (-X,+Z)=BL (Front-Left/Right)
    addFace(
      [[-hw, hh, -hd], [hw, hh, -hd], [hw, hh, hd], [-hw, hh, hd]],
      [0, 1, 0],
      uvRect(u + d, v, w, d, flipX, false)
    );
    // Bottom (-Y): Front (+Z) at v+d, Back (-Z) at v (flipV=true matches Minecraft ModelPart.Cube)
    addFace(
      [[-hw, -hh, hd], [hw, -hh, hd], [hw, -hh, -hd], [-hw, -hh, -hd]],
      [0, -1, 0],
      uvRect(u + d + w, v, w, d, flipX, true)
    );

    return {
      positions: new Float32Array(positions),
      normals: new Float32Array(normals),
      uvs: new Float32Array(uvs),
      indices: new Uint16Array(indices),
    };
  }

  function createDefaultSkinCanvas() {
    const c = document.createElement("canvas");
    c.width = 64;
    c.height = 64;
    const ctx = c.getContext("2d");
    const fillBox = (u, v, w, h, d, cFront, cSide, cTop) => {
      ctx.fillStyle = cTop || cFront;
      ctx.fillRect(u + d, v, w, d);
      ctx.fillRect(u + d + w, v, w, d);
      ctx.fillStyle = cSide || cFront;
      ctx.fillRect(u, v + d, d, h);
      ctx.fillRect(u + d + w, v + d, d, h);
      ctx.fillStyle = cFront;
      ctx.fillRect(u + d, v + d, w, h);
      ctx.fillRect(u + d + w + d, v + d, w, h);
    };
    // Head
    fillBox(0, 0, 8, 8, 8, "#d4a37f", "#be8c68", "#3b2416");
    ctx.fillStyle = "#3b2416";
    ctx.fillRect(8, 8, 8, 2);
    ctx.fillRect(8, 10, 1, 1);
    ctx.fillRect(15, 10, 1, 1);
    ctx.fillRect(0, 8, 8, 3);
    ctx.fillRect(16, 8, 8, 3);
    ctx.fillRect(24, 8, 8, 7);
    // Eyes & mouth
    ctx.fillStyle = "#ffffff";
    ctx.fillRect(9, 12, 2, 1);
    ctx.fillRect(13, 12, 2, 1);
    ctx.fillStyle = "#5c4ae8";
    ctx.fillRect(10, 12, 1, 1);
    ctx.fillRect(13, 12, 1, 1);
    ctx.fillStyle = "#915842";
    ctx.fillRect(11, 14, 2, 1);
    // Torso (Void hoodie)
    fillBox(16, 16, 8, 12, 4, "#6f5ce0", "#5544b8", "#7f6df2");
    ctx.fillStyle = "#a99cff";
    ctx.fillRect(23, 21, 2, 2);
    // Arms (Right & Left)
    fillBox(40, 16, 4, 12, 4, "#6f5ce0", "#5544b8", "#7f6df2");
    ctx.fillStyle = "#d4a37f";
    ctx.fillRect(40, 28, 16, 4);
    fillBox(32, 48, 4, 12, 4, "#6f5ce0", "#5544b8", "#7f6df2");
    ctx.fillStyle = "#d4a37f";
    ctx.fillRect(32, 60, 16, 4);
    // Legs
    fillBox(0, 16, 4, 12, 4, "#2b2f42", "#202333", "#2b2f42");
    ctx.fillStyle = "#141620";
    ctx.fillRect(0, 29, 16, 3);
    fillBox(16, 48, 4, 12, 4, "#2b2f42", "#202333", "#2b2f42");
    ctx.fillStyle = "#141620";
    ctx.fillRect(16, 61, 16, 3);
    return c;
  }

  function createThemeCapeCanvas(themeId) {
    const c = document.createElement("canvas");
    c.width = 64;
    c.height = 32;
    const ctx = c.getContext("2d");
    const pal = themeId === "cyber-tactical"
      ? ["#9333ea", "#6b21a8", "#e9d5ff"]
      : themeId === "console-deck"
      ? ["#4ec986", "#257a4d", "#dcf5e7"]
      : themeId === "bento-studio"
      ? ["#e6678c", "#b54969", "#fff5f8"]
      : ["#7f6df2", "#4c3cb8", "#dcd6ff"];
    ctx.fillStyle = pal[1];
    ctx.fillRect(0, 0, 24, 18);
    ctx.fillStyle = pal[0];
    ctx.fillRect(1, 1, 10, 16);
    ctx.fillRect(12, 1, 10, 16);
    ctx.fillStyle = pal[2];
    ctx.fillRect(5, 4, 2, 2);
    ctx.fillRect(4, 6, 4, 2);
    ctx.fillRect(5, 8, 2, 2);
    return c;
  }

  function getPartsSpec(modelType, is64x64) {
    const armW = modelType === "slim" ? 3 : 4;
    const armPivotX = 4 + armW / 2;
    const parts = [
      { id: "head", w: 8, h: 8, d: 8, u: 0, v: 0, pivot: [0, 8, 0], offset: [0, 4, 0], inflate: 0, flipX: false },
      { id: "headLayer", w: 8, h: 8, d: 8, u: 32, v: 0, pivot: [0, 8, 0], offset: [0, 4, 0], inflate: 0.5, flipX: false },
      { id: "torso", w: 8, h: 12, d: 4, u: 16, v: 16, pivot: [0, 2, 0], offset: [0, 0, 0], inflate: 0, flipX: false },
      { id: "rightArm", w: armW, h: 12, d: 4, u: 40, v: 16, pivot: [-armPivotX, 6, 0], offset: [0, -4, 0], inflate: 0, flipX: false },
      { id: "leftArm", w: armW, h: 12, d: 4, u: is64x64 ? 32 : 40, v: is64x64 ? 48 : 16, pivot: [armPivotX, 6, 0], offset: [0, -4, 0], inflate: 0, flipX: !is64x64 },
      { id: "rightLeg", w: 4, h: 12, d: 4, u: 0, v: 16, pivot: [-2, -4, 0], offset: [0, -6, 0], inflate: 0, flipX: false },
      { id: "leftLeg", w: 4, h: 12, d: 4, u: is64x64 ? 16 : 0, v: is64x64 ? 48 : 16, pivot: [2, -4, 0], offset: [0, -6, 0], inflate: 0, flipX: !is64x64 },
    ];
    if (is64x64) {
      parts.push(
        { id: "torsoLayer", w: 8, h: 12, d: 4, u: 16, v: 32, pivot: [0, 2, 0], offset: [0, 0, 0], inflate: 0.25, flipX: false },
        { id: "rightArmLayer", w: armW, h: 12, d: 4, u: 40, v: 32, pivot: [-armPivotX, 6, 0], offset: [0, -4, 0], inflate: 0.25, flipX: false },
        { id: "leftArmLayer", w: armW, h: 12, d: 4, u: 48, v: 48, pivot: [armPivotX, 6, 0], offset: [0, -4, 0], inflate: 0.25, flipX: false },
        { id: "rightLegLayer", w: 4, h: 12, d: 4, u: 0, v: 32, pivot: [-2, -4, 0], offset: [0, -6, 0], inflate: 0.25, flipX: false },
        { id: "leftLegLayer", w: 4, h: 12, d: 4, u: 0, v: 48, pivot: [2, -4, 0], offset: [0, -6, 0], inflate: 0.25, flipX: false }
      );
    }
    return parts;
  }

  function computePose(animMode, phase) {
    const s = Math.sin(phase);
    const c = Math.cos(phase);
    if (animMode === "run") {
      return {
        bodyY: Math.abs(c) * 1.1,
        bodyLean: 0.12,
        headYaw: s * 0.06,
        headPitch: -0.05,
        armSwing: s * 0.95,
        armSpread: 0.06,
        legSwing: s * 0.95,
        capePitch: 0.55 + Math.abs(s) * 0.16,
      };
    }
    if (animMode === "walk") {
      return {
        bodyY: Math.abs(c) * 0.55,
        bodyLean: 0.04,
        headYaw: s * 0.04,
        headPitch: 0,
        armSwing: s * 0.55,
        armSpread: 0.04,
        legSwing: s * 0.55,
        capePitch: 0.28 + Math.abs(s) * 0.08,
      };
    }
    return {
      bodyY: Math.sin(phase * 0.5) * 0.25,
      bodyLean: 0,
      headYaw: Math.sin(phase * 0.35) * 0.08,
      headPitch: Math.cos(phase * 0.3) * 0.03,
      armSwing: Math.sin(phase * 0.5) * 0.05,
      armSpread: 0.035,
      legSwing: 0,
      capePitch: 0.08 + Math.sin(phase * 0.6) * 0.03,
    };
  }

  class VoidSkin3D {
    constructor(canvas) {
      this.canvas = canvas;
      this.yaw = 0.45;
      this.pitch = 0.14;
      this.distance = 62;
      this.skinImage = null;
      this.is64x64 = true;
      this.lastState = { animMode: "idle", phase: 0, modelType: "classic", showCape: false, theme: "misty-stage" };
      this.dragging = false;
      this.lastX = 0;
      this.lastY = 0;

      this.defaultSkinCanvas = createDefaultSkinCanvas();
      this.capeTheme = null;
      this.gl = this.initWebGL();
      if (!this.gl) {
        this.ctx2d = canvas.getContext("2d");
      }
      this.bindInput();
      this.render(this.lastState);
    }

    initWebGL() {
      const gl = this.canvas.getContext("webgl", { alpha: true, antialias: true, premultipliedAlpha: false });
      if (!gl) return null;

      const vsSrc = `
        attribute vec3 aPos;
        attribute vec3 aNorm;
        attribute vec2 aUV;
        uniform mat4 uMVP;
        uniform mat3 uNormalMat;
        varying vec2 vUV;
        varying vec3 vNorm;
        void main() {
          gl_Position = uMVP * vec4(aPos, 1.0);
          vUV = aUV;
          vNorm = normalize(uNormalMat * aNorm);
        }
      `;
      const fsSrc = `
        precision mediump float;
        uniform sampler2D uTex;
        varying vec2 vUV;
        varying vec3 vNorm;
        void main() {
          vec4 c = texture2D(uTex, vUV);
          if (c.a < 0.1) discard;
          vec3 lightDir = normalize(vec3(0.45, 0.75, 0.65));
          float diff = max(dot(normalize(vNorm), lightDir), 0.0);
          float shade = 0.66 + 0.34 * diff;
          gl_FragColor = vec4(c.rgb * shade, c.a);
        }
      `;
      const compile = (type, src) => {
        const sh = gl.createShader(type);
        gl.shaderSource(sh, src);
        gl.compileShader(sh);
        if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
          console.error("Skin3D shader error:", gl.getShaderInfoLog(sh));
          return null;
        }
        return sh;
      };
      const vs = compile(gl.VERTEX_SHADER, vsSrc);
      const fs = compile(gl.FRAGMENT_SHADER, fsSrc);
      if (!vs || !fs) return null;

      const prog = gl.createProgram();
      gl.attachShader(prog, vs);
      gl.attachShader(prog, fs);
      gl.linkProgram(prog);
      if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return null;

      this.prog = prog;
      this.loc = {
        aPos: gl.getAttribLocation(prog, "aPos"),
        aNorm: gl.getAttribLocation(prog, "aNorm"),
        aUV: gl.getAttribLocation(prog, "aUV"),
        uMVP: gl.getUniformLocation(prog, "uMVP"),
        uNormalMat: gl.getUniformLocation(prog, "uNormalMat"),
        uTex: gl.getUniformLocation(prog, "uTex"),
      };
      this.skinTex = gl.createTexture();
      this.capeTex = gl.createTexture();
      this.meshCache = new Map();
      this.uploadTexture(this.skinTex, this.defaultSkinCanvas);
      return gl;
    }

    uploadTexture(tex, source) {
      const gl = this.gl;
      if (!gl) return;
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      try {
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
      } catch (e) {
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, this.defaultSkinCanvas);
      }
    }

    getOrBuildMesh(key, builder) {
      if (this.meshCache.has(key)) return this.meshCache.get(key);
      const gl = this.gl;
      const geom = builder();
      const posBuf = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, posBuf);
      gl.bufferData(gl.ARRAY_BUFFER, geom.positions, gl.STATIC_DRAW);
      const normBuf = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, normBuf);
      gl.bufferData(gl.ARRAY_BUFFER, geom.normals, gl.STATIC_DRAW);
      const uvBuf = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, uvBuf);
      gl.bufferData(gl.ARRAY_BUFFER, geom.uvs, gl.STATIC_DRAW);
      const idxBuf = gl.createBuffer();
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, idxBuf);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, geom.indices, gl.STATIC_DRAW);
      const entry = { posBuf, normBuf, uvBuf, idxBuf, count: geom.indices.length };
      this.meshCache.set(key, entry);
      return entry;
    }

    setSkinImage(img) {
      this.skinImage = img || null;
      this.is64x64 = img ? (img.naturalHeight >= 64 || img.height >= 64) : true;
      if (this.gl) {
        this.uploadTexture(this.skinTex, img || this.defaultSkinCanvas);
      }
      this.render(this.lastState);
    }

    setAngle(yaw, pitch) {
      if (typeof yaw === "number") this.yaw = yaw;
      if (typeof pitch === "number") this.pitch = Math.max(-0.85, Math.min(0.85, pitch));
      this.render(this.lastState);
    }

    bindInput() {
      this.canvas.addEventListener("mousedown", (e) => {
        this.dragging = true;
        this.lastX = e.clientX;
        this.lastY = e.clientY;
        this.canvas.style.cursor = "grabbing";
      });
      window.addEventListener("mouseup", () => {
        if (!this.dragging) return;
        this.dragging = false;
        this.canvas.style.cursor = "grab";
      });
      window.addEventListener("mousemove", (e) => {
        if (!this.dragging) return;
        const dx = e.clientX - this.lastX;
        const dy = e.clientY - this.lastY;
        this.lastX = e.clientX;
        this.lastY = e.clientY;
        this.yaw += dx * 0.016;
        this.pitch = Math.max(-0.85, Math.min(0.85, this.pitch + dy * 0.012));
        this.render(this.lastState);
      });
      this.canvas.addEventListener("wheel", (e) => {
        e.preventDefault();
        this.distance = Math.max(42, Math.min(86, this.distance + (e.deltaY > 0 ? 3 : -3)));
        this.render(this.lastState);
      }, { passive: false });
      this.canvas.addEventListener("dblclick", () => {
        this.yaw = 0.45;
        this.pitch = 0.14;
        this.distance = 62;
        this.render(this.lastState);
      });
    }

    buildPartModelMatrix(partId, spec, pose) {
      let m = mat4Translate(mat4Identity(), 0, pose.bodyY - 1, 0);
      if (pose.bodyLean) m = mat4RotateX(m, pose.bodyLean);
      m = mat4Translate(m, spec.pivot[0], spec.pivot[1], spec.pivot[2]);
      if (partId === "head" || partId === "headLayer") {
        m = mat4RotateY(m, pose.headYaw);
        m = mat4RotateX(m, pose.headPitch);
      } else if (partId === "rightArm" || partId === "rightArmLayer") {
        m = mat4RotateX(m, -pose.armSwing);
        m = mat4RotateZ(m, -pose.armSpread);
      } else if (partId === "leftArm" || partId === "leftArmLayer") {
        m = mat4RotateX(m, pose.armSwing);
        m = mat4RotateZ(m, pose.armSpread);
      } else if (partId === "rightLeg" || partId === "rightLegLayer") {
        m = mat4RotateX(m, pose.legSwing);
      } else if (partId === "leftLeg" || partId === "leftLegLayer") {
        m = mat4RotateX(m, -pose.legSwing);
      } else if (partId === "cape") {
        m = mat4RotateX(m, pose.capePitch);
      }
      m = mat4Translate(m, spec.offset[0], spec.offset[1], spec.offset[2]);
      return m;
    }

    render(state) {
      if (state) this.lastState = { ...this.lastState, ...state };
      if (!this.canvas || this.canvas.clientWidth === 0 || this.canvas.clientHeight === 0) {
        return;
      }
      const { animMode, phase, modelType, showCape, theme } = this.lastState;
      const pose = computePose(animMode, phase);
      if (this.gl) {
        this.renderWebGL(pose, modelType, showCape, theme);
      } else if (this.ctx2d) {
        this.renderSoftware3D(pose, modelType, showCape, theme);
      }
    }

    renderWebGL(pose, modelType, showCape, theme) {
      const gl = this.gl;
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const cssW = this.canvas.clientWidth || 260;
      const cssH = this.canvas.clientHeight || 330;
      const targetW = Math.round(cssW * dpr);
      const targetH = Math.round(cssH * dpr);
      if (this.canvas.width !== targetW || this.canvas.height !== targetH) {
        this.canvas.width = targetW;
        this.canvas.height = targetH;
      }

      gl.viewport(0, 0, targetW, targetH);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.enable(gl.DEPTH_TEST);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
      gl.useProgram(this.prog);

      const proj = mat4Perspective((36 * Math.PI) / 180, targetW / targetH, 1, 200);
      let view = mat4Translate(mat4Identity(), 0, -0.5, -this.distance);
      view = mat4RotateX(view, this.pitch);
      view = mat4RotateY(view, this.yaw);
      const vp = mat4Multiply(proj, view);

      const texH = this.is64x64 ? 64 : 32;
      const parts = getPartsSpec(modelType, this.is64x64);

      const drawMesh = (mesh, modelMat, tex) => {
        const mvp = mat4Multiply(vp, modelMat);
        const normMat = mat3FromMat4(modelMat);
        gl.uniformMatrix4fv(this.loc.uMVP, false, mvp);
        gl.uniformMatrix3fv(this.loc.uNormalMat, false, normMat);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, tex);
        gl.uniform1i(this.loc.uTex, 0);

        gl.bindBuffer(gl.ARRAY_BUFFER, mesh.posBuf);
        gl.enableVertexAttribArray(this.loc.aPos);
        gl.vertexAttribPointer(this.loc.aPos, 3, gl.FLOAT, false, 0, 0);

        gl.bindBuffer(gl.ARRAY_BUFFER, mesh.normBuf);
        gl.enableVertexAttribArray(this.loc.aNorm);
        gl.vertexAttribPointer(this.loc.aNorm, 3, gl.FLOAT, false, 0, 0);

        gl.bindBuffer(gl.ARRAY_BUFFER, mesh.uvBuf);
        gl.enableVertexAttribArray(this.loc.aUV);
        gl.vertexAttribPointer(this.loc.aUV, 2, gl.FLOAT, false, 0, 0);

        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, mesh.idxBuf);
        gl.drawElements(gl.TRIANGLES, mesh.count, gl.UNSIGNED_SHORT, 0);
      };

      for (const spec of parts) {
        const key = `${spec.id}:${modelType}:${texH}`;
        const mesh = this.getOrBuildMesh(key, () =>
          buildBoxGeometry(spec.w, spec.h, spec.d, spec.u, spec.v, 64, texH, spec.inflate, spec.flipX)
        );
        drawMesh(mesh, this.buildPartModelMatrix(spec.id, spec, pose), this.skinTex);
      }

      if (showCape) {
        if (this.capeTheme !== theme) {
          this.capeTheme = theme;
          this.uploadTexture(this.capeTex, createThemeCapeCanvas(theme));
        }
        const capeSpec = { id: "cape", pivot: [0, 8, -2.3], offset: [0, -8, -0.5] };
        const capeMesh = this.getOrBuildMesh("cape", () => buildBoxGeometry(10, 16, 1, 0, 0, 64, 32, 0, false));
        drawMesh(capeMesh, this.buildPartModelMatrix("cape", capeSpec, pose), this.capeTex);
      }
    }

    // 3D software fallback if WebGL is disabled
    renderSoftware3D(pose, modelType, showCape, theme) {
      const ctx = this.ctx2d;
      const w = this.canvas.width;
      const h = this.canvas.height;
      ctx.clearRect(0, 0, w, h);

      let view = mat4Translate(mat4Identity(), 0, -0.5, -this.distance);
      view = mat4RotateX(view, this.pitch);
      view = mat4RotateY(view, this.yaw);
      const scale = h * 1.45;
      const parts = getPartsSpec(modelType, true).filter((p) => !p.id.endsWith("Layer"));
      if (showCape) {
        parts.push({ id: "cape", w: 10, h: 16, d: 1, pivot: [0, 8, -2.3], offset: [0, -8, -0.5] });
      }
      const pal = theme === "cyber-tactical"
        ? ["#e9d5ff", "#9333ea", "#1e1b2e", "#6b21a8"]
        : theme === "console-deck"
        ? ["#dcf5e7", "#4ec986", "#22332a", "#2e9e62"]
        : ["#e6cfb8", "#7f6df2", "#282c3d", "#5949bd"];

      const quads = [];
      for (const spec of parts) {
        const m = mat4Multiply(view, this.buildPartModelMatrix(spec.id, spec, pose));
        const hw = spec.w / 2, hh = spec.h / 2, hd = spec.d / 2;
        const baseColor = spec.id === "head" ? pal[0] : spec.id === "cape" ? pal[3] : spec.id.includes("Leg") ? pal[2] : pal[1];
        const faces = [
          [[-hw, hh, hd], [hw, hh, hd], [hw, -hh, hd], [-hw, -hh, hd], 1.0],
          [[hw, hh, -hd], [-hw, hh, -hd], [-hw, -hh, -hd], [hw, -hh, -hd], 0.72],
          [[-hw, hh, -hd], [-hw, hh, hd], [-hw, -hh, hd], [-hw, -hh, -hd], 0.82],
          [[hw, hh, hd], [hw, hh, -hd], [hw, -hh, -hd], [hw, -hh, hd], 0.86],
          [[-hw, hh, -hd], [-hw, hh, hd], [hw, hh, hd], [hw, hh, -hd], 0.94],
          [[-hw, -hh, hd], [-hw, -hh, -hd], [hw, -hh, -hd], [hw, -hh, hd], 0.6],
        ];
        for (const f of faces) {
          const pts = [];
          let zSum = 0;
          for (let i = 0; i < 4; i++) {
            const [vx, vy, vz] = f[i];
            const tx = m[0] * vx + m[4] * vy + m[8] * vz + m[12];
            const ty = m[1] * vx + m[5] * vy + m[9] * vz + m[13];
            const tz = m[2] * vx + m[6] * vy + m[10] * vz + m[14];
            zSum += tz;
            const px = w / 2 + (tx / -tz) * scale;
            const py = h / 2 - (ty / -tz) * scale;
            pts.push([px, py]);
          }
          const cross = (pts[1][0] - pts[0][0]) * (pts[2][1] - pts[0][1]) - (pts[1][1] - pts[0][1]) * (pts[2][0] - pts[0][0]);
          if (cross < 0) quads.push({ pts, z: zSum / 4, color: baseColor, shade: f[4] });
        }
      }
      quads.sort((a, b) => a.z - b.z);
      for (const q of quads) {
        ctx.beginPath();
        ctx.moveTo(q.pts[0][0], q.pts[0][1]);
        for (let i = 1; i < 4; i++) ctx.lineTo(q.pts[i][0], q.pts[i][1]);
        ctx.closePath();
        ctx.fillStyle = q.color;
        ctx.globalAlpha = q.shade;
        ctx.fill();
      }
      ctx.globalAlpha = 1;
    }
  }

  global.VoidSkin3D = VoidSkin3D;
})(window);
