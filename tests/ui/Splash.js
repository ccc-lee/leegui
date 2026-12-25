// The splash page shows progress, then the real page answers lookups from the table Lee built.
const $ = (id) => document.getElementById(id);
const seen = new Set();
for (let i = 0; i < 400 && $('app').style.display !== 'block'; i++) { seen.add($('loading').textContent.replace(/\d+%/, 'N%')); await leeguiSleep(25); }
await leeguiSleep(600);
const ask = async (n) => { $('n').value = n; $('ask').click(); await leeguiSleep(150); return $('answer').textContent; };
leeguiTestDone(`progress ${seen.has('sieving… N%')}, splash gone ${!$('splash')}, ${await ask(7919)}; ${await ask(1999999)}; ${await ask(1999993)}; ${await ask(5000000)}`);
