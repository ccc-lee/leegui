// The clock follows UTC; the stopwatch counts about 1.2 s between start and stop, then holds.
const $ = (id) => document.getElementById(id);
await leeguiSleep(1500);
const [h, m, s] = $('clock').textContent.split(':').map(Number);
const now = new Date();
const diff = Math.abs((h * 3600 + m * 60 + s) - (now.getUTCHours() * 3600 + now.getUTCMinutes() * 60 + now.getUTCSeconds()));
const date = $('date').textContent === now.toISOString().slice(0, 10) + ' (UTC)';
$('start').click(); await leeguiSleep(1200); $('stop').click(); await leeguiSleep(300);
const held = Number($('watch').textContent);
await leeguiSleep(500);
const still = Number($('watch').textContent) === held;
$('reset').click(); await leeguiSleep(300);
leeguiTestDone(`clock ${diff <= 2}, date ${date}, watch ${held >= 1.0 && held <= 1.6}, held ${still}, reset ${$('watch').textContent}, pushed ${Number($('updates').textContent) > 10}`);
