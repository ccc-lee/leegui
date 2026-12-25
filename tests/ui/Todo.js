// Add two items (one empty: an error), toggle, remove, clear the done ones.
const $ = (id) => document.getElementById(id);
const texts = () => [...document.querySelectorAll('#list li')].map(li => (li.className === 'done' ? '+' : '-') + li.querySelector('span').textContent).join(',');
const submit = async (t) => { $('text').value = t; $('form').requestSubmit(); await leeguiSleep(150); };
await leeguiSleep(300);
const start = texts();
await submit('   ');
const err = $('error').textContent;
await submit('Buy milk');
document.querySelectorAll('#list li input')[1].click(); await leeguiSleep(150);
document.querySelectorAll('#list li button')[2].click(); await leeguiSleep(150);
const before = texts() + ' / ' + $('summary').textContent;
$('clear').click(); await leeguiSleep(150);
leeguiTestDone(`${start} | ${err} | ${before} | ${texts()} / ${$('summary').textContent}`);
