const { chromium } = require(process.env.PW);
(async () => {
  const b = await chromium.launch({ executablePath: process.env.CHROME });
  try {
    const p = await b.newPage();
    const errs = []; p.on('pageerror', e => errs.push(String(e)));
    await p.goto('file://' + process.argv[2] + '/core/option/index.html');
    await p.fill('#search', 'is_some');
    const hits = await p.$$eval('#results a', as => as.slice(0, 5).map(a => a.textContent + ' -> ' + a.getAttribute('href')));
    console.log('hits', JSON.stringify(hits, null, 1));
    await p.click('#results a');
    console.log('after click', p.url());
    // follow a source link
    const src = await p.$eval('section.item a.src', a => a.href);
    await p.goto(src);
    const hl = await p.$$eval('.line.hl', ls => ls.length);
    console.log('source', src, 'highlighted lines', hl);
    await p.screenshot({ path: process.argv[3] + '/shot-source.png' });
    await p.goto('file://' + process.argv[2] + '/core/option/index.html#impl.Option-T-');
    await p.screenshot({ path: process.argv[3] + '/shot-option.png' });
    console.log('errors', errs);
  } finally { await b.close(); }
})();
