// All sounds are made locally. Selecting a scene never opens an audio device.
const IsletAudio = (() => {
  'use strict';
  const rate = 16000;
  const between = (a, b) => a + Math.random() * (b - a);
  const scenes = {
    // Ambient levels are RMS amplitudes, before the master fade.
    plains:   { air: .012, water: .011, speed: 1,    notes: [523, 587, 784] },
    cherry:   { air: .012, water: .007, speed: 1.08, notes: [587, 659, 880, 988] },
    taiga:    { air: .015, water: .003, speed: .72,  notes: [330, 392, 494] },
    mushroom: { air: .009, water: .009, speed: .84,  notes: [392, 440, 523, 659] }
  };
  let scene = scenes.plains, night = false, enabled = false;
  let ctx, master, air, water, accent, driftTimer, accentTimer, sleepTimer;

  // Two independent stereo beds of different lengths. Roll off both the low
  // rumble and high hiss, and overlap the ends to avoid clicks at the seam.
  function texture(stream) {
    const length = stream ? 141797 : 217229, overlap = 1000;
    const buffer = ctx.createBuffer(2, length, rate);
    const cutoff = stream ? .65 : .23, floor = stream ? .18 : .035;
    for (let channel = 0; channel < 2; channel++) {
      const data = buffer.getChannelData(channel);
      let a = 0, b = 0, c = 0, energy = 0;
      for (let i = -120; i < length + overlap; i++) {
        a += cutoff * (between(-1, 1) - a);
        b += cutoff * (a - b);
        c += floor * (b - c);
        const v = b - c;
        if (i < 0) continue;
        if (i < length) {
          data[i] = v;
          energy += v * v;
        } else {
          const j = i - length, f = j * Math.PI / (2 * overlap);
          data[j] = v * Math.cos(f) + data[j] * Math.sin(f);
        }
      }
      const scale = Math.sqrt(length / energy);
      for (let i = 0; i < length; i++) data[i] *= scale;
    }
    const source = ctx.createBufferSource(), gain = ctx.createGain();
    source.buffer = buffer;
    source.loop = true;
    gain.gain.value = 0;
    source.connect(gain).connect(master);
    source.start();
    return { source, gain: gain.gain };
  }

  // One distant call, or the freely decaying partials of a small wind chime.
  function motif() {
    const bird = !night && scene === scenes.plains;
    const buffer = ctx.createBuffer(2, 3 * rate, rate);
    const left = buffer.getChannelData(0), right = buffer.getChannelData(1);
    const pan = between(.22, .78), l = Math.sqrt(1 - pan), r = Math.sqrt(pan);
    const base = scene.notes[Math.floor(Math.random() * scene.notes.length)];
    const count = bird ? 2 : 1;
    for (let n = 0; n < count; n++) {
      const offset = n ? Math.floor(rate * between(.24, .32)) : 0;
      const seconds = bird ? between(.105, .18) : 2.8;
      const pitch = bird ? between(1550, 1840) + n * 135 : base * (night ? .75 : 1);
      const level = bird ? .014 : night ? .022 : .032;
      let phase = 0;
      for (let i = 0; i < rate * seconds; i++) {
        const time = i / rate, u = time / seconds;
        const bend = bird ? 1 + .23 * Math.sin(u * 4.1 - .55) : 1;
        phase += 2 * Math.PI * pitch * bend / rate;
        const sample = bird
          ? Math.sin(phase) * Math.sin(Math.PI * u) ** 2
          : (1 - Math.exp(-80 * time)) * (1 - u) *
            (Math.sin(phase) * Math.exp(-1.8 * time) +
             .35 * Math.sin(phase * 2.012) * Math.exp(-3 * time) +
             .12 * Math.sin(phase * 3.73) * Math.exp(-5 * time));
        const j = offset + i;
        left[j] += sample * level * l;
        right[j] += sample * level * r;
        // A single soft reflection from the opposite bank.
        left[j + 1280] += sample * level * r * .14;
        right[j + 1280] += sample * level * l * .14;
      }
    }
    return buffer;
  }

  function drift() {
    clearTimeout(driftTimer);
    const shade = night ? .74 : 1, now = ctx.currentTime;
    air.gain.setTargetAtTime(scene.air * shade * between(.75, 1.12), now, 1.3);
    water.gain.setTargetAtTime(scene.water * shade * between(.82, 1.1), now, 1);
    air.source.playbackRate.setTargetAtTime(scene.speed * between(.89, 1.05), now, 1.4);
    water.source.playbackRate.setTargetAtTime(between(.84, 1.1), now, 1.7);
    driftTimer = setTimeout(drift, between(2800, 6500));
  }

  function schedule(first) {
    clearTimeout(accentTimer);
    accentTimer = setTimeout(() => {
      if (!enabled || document.hidden) return;
      const voice = ctx.createBufferSource();
      voice.buffer = motif();
      voice.connect(master);
      voice.onended = () => {
        voice.disconnect();
        if (accent === voice) accent = null;
      };
      accent = voice;
      voice.start();
      schedule(false);
    }, first ? between(4500, 9000) : between(13500, 28500));
  }

  function setScene(biome, dark) {
    const next = Object.hasOwn(scenes, biome) ? scenes[biome] : scenes.plains;
    if (scene === next && night === !!dark) return;
    scene = next;
    night = !!dark;
    if (enabled && !document.hidden) { drift(); schedule(true); }
  }

  async function sync() {
    clearTimeout(sleepTimer);
    clearTimeout(driftTimer);
    clearTimeout(accentTimer);
    if (!enabled || document.hidden) {
      if (!ctx) return;
      const sleep = () => {
        if (enabled && !document.hidden) return;
        accent?.stop();
        ctx.suspend().catch(() => {});
      };
      if (document.hidden) {
        master.gain.setValueAtTime(0, ctx.currentTime);
        sleep();
      } else {
        master.gain.setTargetAtTime(0, ctx.currentTime, .036);
        sleepTimer = setTimeout(sleep, 210);
      }
      return;
    }
    try {
      if (!ctx) {
        const Audio = window.AudioContext || window.webkitAudioContext;
        if (!Audio) throw new Error('Web Audio unavailable');
        ctx = new Audio();
        master = ctx.createGain();
        master.gain.value = 0;
        master.connect(ctx.destination);
        air = texture(false);
        water = texture(true);
      }
      await ctx.resume();
      if (!enabled || document.hidden) return;
      master.gain.setTargetAtTime(1, ctx.currentTime, .19);
      drift();
      schedule(true);
    } catch (error) {
      enabled = false;
      if (ctx) await ctx.close().catch(() => {});
      ctx = null;
      throw error;
    }
  }

  async function toggle() {
    enabled = !enabled;
    await sync();
    return enabled;
  }
  document.addEventListener('visibilitychange', () => {
    if (enabled || (document.hidden && ctx)) sync().catch(() => {});
  });
  return { setScene, toggle };
})();
