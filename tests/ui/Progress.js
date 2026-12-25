// Cancel a long count, then run a short one to the end, clicking the page while Lee works.
const $ = (id) => document.getElementById(id);
const until = async (f) => { for (let i = 0; i < 400 && !f(); i++) await leeguiSleep(50); };
$('n').value = '50000000';
$('start').click();
await leeguiSleep(400);
$('tick').click(); $('tick').click();
const ticks = $('ticks').textContent;
const midway = Number($('pct').textContent);
$('cancel').click();
await until(() => $('status').textContent.startsWith('cancelled'));
const cancelled = $('status').textContent.startsWith('cancelled at') && midway < 100;
$('n').value = '100000';
$('start').click();
await until(() => $('status').textContent.startsWith('done'));
leeguiTestDone(`ticks ${ticks}, cancelled ${cancelled}, ${$('status').textContent.replace(/ in \d+ ms/, '')}, ${$('pct').textContent}%`);
