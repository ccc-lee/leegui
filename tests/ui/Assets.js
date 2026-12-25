// The style sheet, the script and the logo came from files; the notes and the listing from Lee.
const $ = (id) => document.getElementById(id);
await leeguiSleep(400);
const color = getComputedStyle(document.querySelector('blockquote')).borderLeftColor;
const logo = document.querySelector('img').naturalWidth > 0;
const first = $('note').textContent;
$('next').click(); await leeguiSleep(150);
const second = $('note').textContent;
const files = [...document.querySelectorAll('#files li')].map(li => li.textContent).join(' ');
leeguiTestDone(`css ${color}, logo ${logo}, ${first} / ${second} / ${files}`);
