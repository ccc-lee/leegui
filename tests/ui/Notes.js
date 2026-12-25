// Save, reopen from the list, refuse a path outside the notes directory, delete.
const $ = (id) => document.getElementById(id);
const pause = () => leeguiSleep(200);
const names = () => [...document.querySelectorAll('#list li')].map(li => li.textContent);
await leeguiSleep(300);
$('name').value = 'test-a.txt'; $('text').value = 'héllo\nworld'; $('save').click(); await pause();
const saved = $('status').textContent;
$('new').click(); await pause();
[...document.querySelectorAll('#list li')].find(li => li.textContent === 'test-a.txt').click(); await pause();
const reopened = JSON.stringify($('text').value);
$('name').value = '../escape.txt'; $('save').click(); await pause();
const refused = $('status').textContent.startsWith('error: not a note name');
$('name').value = 'test-a.txt'; $('delete').click(); await pause();
leeguiTestDone(`${saved}, reopened ${reopened}, refused ${refused}, ${$('status').textContent}, listed after ${names().includes('test-a.txt')}`);
