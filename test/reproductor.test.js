import test, { mock } from 'node:test';
import assert from 'node:assert/strict';

// Un <video> de mentira que avanza con el reloj simulado. freezeMs: lo que se congela tras cambiar la
// velocidad (WebKit, medido el 2026-12-03: unos 150 ms normales y luego cerca de 1 s parado); seekMs y
// lagMs: lo que tarda un salto y lo que tarda después en volver a andar. Arranca 300 ms después de play().
function fakeMedia({ freezeMs, seekMs, lagMs }) {
  let pos = 0, rate = 1, startAt = Infinity, stillFrom = 0, stillUntil = 0, seekTo = null, seekEnd = 0;
  const stall = (from, ms) => { stillFrom = from; stillUntil = Math.max(stillUntil, from + ms); };
  const media = {
    seeks: 0, rates: 0, preload: '', playsInline: false, muted: true, volume: 1, paused: true, ended: false, readyState: 4,
    get seeking() { return seekTo != null; },
    get currentTime() { return seekTo ?? pos; },
    set currentTime(v) { media.seeks += 1; seekTo = v; seekEnd = Date.now() + seekMs; },
    get playbackRate() { return rate; },
    set playbackRate(v) { if (v !== rate && freezeMs) stall(Date.now() + 150, freezeMs); if (v !== rate) media.rates += 1; rate = v; },
    play() { media.paused = false; startAt = Date.now() + 300; return Promise.resolve(); },
    pause() { media.paused = true; },
    getAttribute: () => 'video.mp4', addEventListener() {}, removeAttribute() {}, load() {}, remove() {},
    step(ms) {
      const now = Date.now();
      if (seekTo != null && now >= seekEnd) { pos = seekTo; seekTo = null; stall(now, lagMs); }
      const still = now >= stillFrom && now < stillUntil;
      if (!media.paused && seekTo == null && now >= startAt && !still) pos += (ms / 1000) * rate;
    },
  };
  return media;
}

async function play(engine, media, script) {
  mock.timers.enable({ apis: ['setInterval', 'Date'], now: 1_000_000 });
  mock.method(performance, 'now', () => Date.now());
  globalThis.document = { addEventListener() {}, removeEventListener() {} };
  try {
    // Cada motor con su copia del módulo: lo que aprende el reproductor vale para toda la página.
    const { createPlayer } = await import(`../web/modules/projection/player.js?${engine}`);
    const player = createPlayer(media);
    const clock = (position) => ({ playing: true, position, at: Date.now(), duration: null });
    const run = (ms) => { for (let t = 0; t < ms; t += 10) { mock.timers.tick(10); media.step(10); } };
    player.apply(clock(0), { sound: true });
    await script({ player, clock, run, drift: () => media.currentTime - (Date.now() - 1_000_000) / 1000 });
    player.stop();
  } finally {
    mock.timers.reset();
    mock.restoreAll();
    delete globalThis.document;
  }
}

test('donde cambiar la velocidad congela el video (WebKit), se deja de acelerar y el salto cae en su punto', async () => {
  const media = fakeMedia({ freezeMs: 1000, seekMs: 120, lagMs: 300 });
  await play('webkit', media, ({ run, drift }) => {
    run(10_000);
    const start = { seeks: media.seeks, rates: media.rates };
    assert.ok(start.seeks <= 4 && start.rates <= 3, `arranque: ${JSON.stringify(start)}`);
    let worst = 0;
    for (let s = 0; s < 120; s += 1) { run(1000); worst = Math.max(worst, Math.abs(drift())); }
    assert.deepEqual([media.seeks - start.seeks, media.rates - start.rates], [0, 0], 'dos minutos sin saltos ni cambios de velocidad');
    assert.ok(worst < 0.15, `desfase máximo ${worst}`);
  });
});

test('donde la velocidad se aplica al momento (Chrome), se sigue corrigiendo acelerando, sin saltar', async () => {
  const media = fakeMedia({ freezeMs: 0, seekMs: 50, lagMs: 0 });
  await play('chrome', media, ({ player, clock, run, drift }) => {
    run(10_000);
    assert.ok(Math.abs(drift()) < 0.07 && media.seeks === 0, `arranque: ${drift()} con ${media.seeks} saltos`);
    // El reloj se adelanta 0,3 s (otra pantalla, otro punto): se alcanza acelerando un poco.
    player.apply(clock((Date.now() - 1_000_000) / 1000 + 0.3), { sound: true });
    const rates = media.rates;
    run(10_000);
    const target = (Date.now() - 1_000_000) / 1000 + 0.3;
    assert.ok(media.rates > rates && media.seeks === 0, `${media.rates - rates} cambios de velocidad y ${media.seeks} saltos`);
    assert.ok(Math.abs(media.currentTime - target) < 0.07, `desfase ${media.currentTime - target}`);
  });
});
