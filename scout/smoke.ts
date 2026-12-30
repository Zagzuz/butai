// Optional Node/Chrome check. The context is offline and no permits exist.
import assert from 'node:assert/strict';
import {chromium} from 'playwright';
import {Site, type RenderCommand, type RenderUpdate} from './compiled_proto/scout';
import {navigate} from './sites/yoshimoto';

const userAgent = 'butai/0.1.0 (+https://github.com/Zagzuz/butai)';
const url = 'https://ngk.yoshimoto.co.jp/schedule/';
const browser = await chromium.launch(process.env.BUTAI_CHROME_PATH
    ? {executablePath: process.env.BUTAI_CHROME_PATH} : {channel: 'chrome'});
try {
    const ctx = await browser.newContext({offline: true, userAgent, serviceWorkers: 'block'});
    async function check(html: string) {
        const page = await ctx.newPage();
        const results: RenderUpdate[] = [];
        const deny = async function* (): AsyncGenerator<RenderCommand> {};
        try {
            const doc = {site: Site.Yoshimoto, url, html, userAgent};
            for await (const update of navigate(page, doc, deny(), AbortSignal.timeout(5000)))
                results.push(update);
        } finally {
            await page.close();
        }
        return results;
    }

    const article = '<article><h3>見本の会</h3><time>2032年1月2日 開演 9:05</time><p>説明</p></article>';
    const html = `<!DOCTYPE html><div class="schedule"><div hidden>${article}</div></div>
        <img src="/poster"><script>
        if (navigator.userAgent === '${userAgent}') setTimeout(() => {
            document.querySelector('.schedule').insertAdjacentHTML('beforeend', '${article}');
        }, 30);
        </script>`;
    assert.deepEqual(await check(html), [{schedule: {shows: [
        {title: '見本の会', date: '2032-01-02', time: '09:05'},
    ]}}]);
    assert.deepEqual(await check('<script src="/assets/js/schedule.js"></script>'),
        [{resourceUrl: new URL('/assets/js/schedule.js', url).href}]);
    assert.deepEqual(await check('<h1>アクセス制限</h1>'), [{blocked: {}}]);
    console.log('Offline Scout smoke checks passed');
} finally {
    await browser.close();
}
