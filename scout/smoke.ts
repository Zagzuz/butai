// Node/Chrome check. The context is offline and no permits exist.
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {chromium} from 'playwright';
import {Site, type RenderCommand, type RenderUpdate} from './compiled_proto/scout';
import {navigate} from './sites/yoshimoto';

const userAgent = 'butai/0.1.0 (+https://github.com/Zagzuz/butai)';
const url = 'https://ngk.yoshimoto.co.jp/schedule/';
const browser = await chromium.launch(process.env.BUTAI_CHROME_PATH
    ? {executablePath: process.env.BUTAI_CHROME_PATH} : {channel: 'chrome'});
try {
    const ctx = await browser.newContext({offline: true, timezoneId: 'Asia/Tokyo', userAgent, serviceWorkers: 'block'});
    async function check(html: string) {
        const page = await ctx.newPage();
        await page.clock.setFixedTime(new Date('2031-12-01T00:00:00+09:00'));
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

    const html = await readFile('fixtures/yoshimoto-synthetic.html', 'utf8');
    const shows = [
        {title: '見本の会', date: '2031-12-31', time: '09:05', performers: ['見本一', '見本二', '見本三']},
        {title: '時刻未定の会', date: '2031-12-31', time: '', performers: ['見本四']},
        {title: '初笑い', date: '2032-01-02', time: '19:30', performers: ['見本五']},
    ];
    assert.deepEqual(await check(html), [{schedule: {shows, confirmedEmpty: false}}]);
    const empty = html.replace("root.replaceChildren(document.querySelector('template').content.cloneNode(true))",
        "{ root.replaceChildren(); document.querySelector('.schedule-none').hidden = false; }");
    assert.deepEqual(await check(empty), [{schedule: {shows: shows.slice(0, 2), confirmedEmpty: false}}]);
    const single = html.replace('data-m="1"', 'data-m="3"');
    assert.deepEqual(await check(single), [{schedule: {shows: shows.slice(0, 2), confirmedEmpty: false}}]);
    const noShows = single.replace('root.hidden = true;', "root.replaceChildren(); document.querySelector('.schedule-none').hidden = false;");
    assert.deepEqual(await check(noShows), [{schedule: {shows: [], confirmedEmpty: true}}]);
    for (const invalid of [
        html.replace('9:05', '25:00'), html.replace('>2</span>', '>32</span>'),
        html.replace('見本の会', ' '), html.replace('data-y="2031"', 'data-y="2030"'),
        html.replace('見本五', '人／'.repeat(129)), empty.replace('この月の公演はまだ登録されていません。', 'エラー'),
    ]) assert.deepEqual(await check(invalid), []);
    assert.deepEqual(await check('<script src="/assets/js/schedule.js"></script>'),
        [{resourceUrl: new URL('/assets/js/schedule.js', url).href}]);
    assert.deepEqual(await check('<h1>アクセス制限</h1>'), [{blocked: {}}]);
    console.log('Offline Scout smoke checks passed');
} finally {
    await browser.close();
}
