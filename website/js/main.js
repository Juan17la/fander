import { detectPlatform } from './pick.js';

const $ = (s, root = document) => root.querySelector(s);
const $$ = (s, root = document) => [...root.querySelectorAll(s)];

// ---------- the visitor's own system ----------
const NAMES = { windows: 'Windows', linux: 'Linux', macos: 'macOS', android: 'Android' };
// iPadOS calls itself a Mac; only an iPad has a Mac user agent and a touch screen.
const ios = /iphone|ipad/i.test(navigator.userAgent) || (/mac/i.test(navigator.userAgent) && navigator.maxTouchPoints > 1);
const platform = ios ? null : detectPlatform(navigator.userAgent);
if (ios) {
  $('#ios').hidden = false;
  $('#get-note').textContent = 'For computers and Android. Not on iPhone or iPad yet.';
}
if (platform) {
  const row = $(`[data-platform="${platform}"]`);
  row.parentElement.prepend(row);
  row.classList.add('yours');
  $('details', row).open = true;
  const get = $('#get');
  get.textContent = `Download for ${NAMES[platform]}`;
  get.href = $('[data-download]', row).href;
  $('#get-note').prepend(`${$('[data-size]', row).textContent}. `);
  // The file starts downloading; meanwhile show how to open it.
  get.addEventListener('click', () => $('#download').scrollIntoView());
}

// ---------- the night ----------
const hours = $$('[data-minutes]').map((el) => ({ el, at: +el.dataset.minutes }));
const fields = $$('.field');
const header = $('.top');
const now = $('[data-now]');
const clock = (m) => {
  const h = Math.floor(m / 60) % 24;
  return `${h % 12 || 12}:${String(Math.floor(m % 60)).padStart(2, '0')} ${h < 12 ? 'am' : 'pm'}`;
};
function tick() {
  const line = header.offsetHeight + 1;
  const under = fields.findLast((f) => f.getBoundingClientRect().top <= line) ?? fields[0];
  const style = getComputedStyle(under);
  header.style.setProperty('--bg', style.getPropertyValue('--bg'));
  header.style.setProperty('--ink', style.getPropertyValue('--ink'));
  header.style.setProperty('--btn', style.getPropertyValue('--btn'));
  header.style.setProperty('--on-btn', style.getPropertyValue('--on-btn'));
  const tops = hours.map((h) => h.el.getBoundingClientRect().top - line);
  const i = Math.max(0, tops.findLastIndex((t) => t <= 0));
  const next = hours[i + 1];
  const part = next ? Math.min(1, Math.max(0, -tops[i] / (tops[i + 1] - tops[i]))) : 0;
  now.textContent = clock(hours[i].at + (next ? (next.at - hours[i].at) * part : 0));
}
let due = false;
const later = () => {
  if (due) return;
  due = true;
  requestAnimationFrame(() => {
    due = false;
    tick();
  });
};
addEventListener('scroll', later, { passive: true });
addEventListener('resize', later);
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', later);
tick();

// ---------- 10:05, the search ----------
const pressed = (b) => b.getAttribute('aria-pressed') === 'true';
const sites = $$('.sites button');
const moods = $$('.moods button');
function search() {
  const on = sites.filter(pressed).map((b) => b.dataset.site);
  const mood = moods.find(pressed).dataset.mood;
  const works = $$('.works li');
  for (const w of works) w.hidden = !on.includes(w.dataset.site) || !w.dataset.tags.split(', ').includes(mood);
  $('[data-none]').hidden = works.some((w) => !w.hidden);
}
for (const b of sites) {
  b.addEventListener('click', () => {
    b.setAttribute('aria-pressed', !pressed(b));
    search();
  });
}
for (const b of moods) {
  b.addEventListener('click', () => {
    for (const m of moods) m.setAttribute('aria-pressed', m === b);
    search();
  });
}

// ---------- 11:15, the page ----------
const sheet = $('.sheet');
const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
// In a light theme the page arrives as paper and goes dark while you look at it, once.
if (!still && !matchMedia('(prefers-color-scheme: dark)').matches && 'IntersectionObserver' in window) {
  const turn = (name) => {
    sheet.dataset.sheet = name;
    $(`[name="sheet"][value="${name}"]`).checked = true;
  };
  turn('paper');
  const dusk = new IntersectionObserver(([e]) => {
    if (!e.isIntersecting) return;
    dusk.disconnect();
    setTimeout(() => sheet.dataset.sheet === 'paper' && !touched && turn('night'), 600);
  }, { rootMargin: '-45% 0px -45% 0px' });
  dusk.observe(sheet);
}
let touched = false;
$('.knobs').addEventListener('input', (e) => {
  touched = true;
  if (e.target.name === 'sheet') sheet.dataset.sheet = e.target.value;
  else sheet.style.setProperty('--size', `${e.target.value / 16}rem`);
});

// ---------- 12:50, the voice ----------
// Clips and the Spanish text were made with Fander itself. `at` is where each sentence starts, in seconds;
// `loud` is the clip's real loudness, 12 digits a second, for the waveform.
const VOICES = {
  emma: { at: [0, 2.16, 3.96, 8.48, 9.92, 11.98, 18.08, 21.89], loud: '3999852477597457536411000065769736776675763100005688676477757516144176368576653665441674864467741100005789647876332100046995564877446436865200003799468743575663555356553466552685340799872057364427557651347985456420000489658741106555896852026989763882733775341000069974126453677467784126398487536555441000' },
  michael: { at: [0, 2.24, 4.02, 9.46, 11, 13.26, 20.03, 23.93], loud: '068698325666863465467210000466789546664675421000074498756545766663264153356337763433564357521216763563677695010000574996445775211000164996466466753544177311000046785566762565654566535444253345427613307699630886685736436574230259965537521000059637961210842589855210387986626457337831310000678861445416663563982137387765666364565211000' },
  dora: {
    at: [0, 3.1, 4.82, 10.25, 12.2, 15.08, 21.7, 25.92],
    loud: '598529858612665988498273763366532000000685788797356541000068984687868747694514577627662667405737658454301698687475154300000008559858468825865300005649838738748761788665755756431000086989599983875573767764532587643566314337798573675668864576654785626535666431000048748857630008467867852000784968576627567754200003968961493875737679787663154577763652310000',
    lang: 'es',
    text: [
      '“Llegas tarde”, dijo una voz desde el escalón.', 'No sonaba enojado.',
      'Sonaba como alguien que había practicado estar enojado, muchas veces, y lo había usado todo.',
      '“El puente estaba fuera.”', '“El puente ha estado fuera desde la primavera.”',
      'Ella movió la lámpara a su otra mano para que pudiera ver su rostro, y luego, como si hubiera sido demasiado, la bajó de nuevo.',
      '“Hay sopa. Es terrible. Entra antes de que empeore.”', 'Se rió, lo que los sorprendió a ambos, y siguió la luz dentro.',
    ],
  },
};
const spoken = $('[data-spoken]');
const lines = $$('[data-s]', spoken);
const english = lines.map((l) => l.textContent);
const play = $('[data-play]');
const said = $('[data-said]');
const voices = $$('[data-voice]');
const audio = new Audio();
audio.preload = 'none';
let voice = 'emma';

// The last couple of seconds of the voice, newest on the right.
const wave = $('[data-wave]');
const bars = Array.from({ length: 28 }, () => wave.appendChild(document.createElement('i')));
function trace(t) {
  const { loud } = VOICES[voice];
  const at = Math.floor(t * 12);
  bars.forEach((b, i) => (b.style.transform = `scaleY(${0.12 + (loud[at - (bars.length - 1 - i)] ?? 0) * 0.098})`));
}

const mark = (i) => lines.forEach((l, n) => l.classList.toggle('on', n === i));
function follow() {
  mark(VOICES[voice].at.findLastIndex((t) => t <= audio.currentTime + 0.05));
  if (!still) trace(audio.currentTime);
  if (!audio.paused) requestAnimationFrame(follow);
}
function choose(name) {
  voice = name;
  const { lang = 'en', text = english } = VOICES[name];
  spoken.lang = lang;
  lines.forEach((l, i) => (l.textContent = text[i]));
  for (const b of voices) b.setAttribute('aria-pressed', b.dataset.voice === name);
  audio.src = `assets/voices/${name}.mp3`;
}
const start = () => audio.play().catch(() => {
  if (audio.error) said.textContent = 'The sample did not load. Check your connection and press play again.';
});
choose(voice);
trace(3);
play.addEventListener('click', () => (audio.paused ? start() : audio.pause()));
for (const b of voices) {
  b.addEventListener('click', () => {
    choose(b.dataset.voice);
    start();
  });
}
// Click a sentence to hear it from there, as in the app.
lines.forEach((l, i) => l.addEventListener('click', () => {
  const go = () => {
    audio.currentTime = VOICES[voice].at[i];
    start();
  };
  if (audio.readyState) go();
  else {
    audio.addEventListener('loadedmetadata', go, { once: true });
    audio.load();
  }
}));
audio.addEventListener('play', () => {
  document.body.classList.add('speaking');
  play.setAttribute('aria-label', 'Pause the sample');
  said.textContent = `${$(`[data-voice="${voice}"]`).textContent.split(',')[0]} is reading.`;
  follow();
});
audio.addEventListener('pause', () => {
  document.body.classList.remove('speaking');
  play.setAttribute('aria-label', 'Play the sample');
});
audio.addEventListener('ended', () => {
  mark(-1);
  said.textContent = 'In the app, the next chapter would start now.';
});
