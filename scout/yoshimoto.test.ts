import {expect, test, spyOn} from 'bun:test';
import {EventEmitter} from 'node:events';
import {chromium, type Browser, type BrowserContextOptions} from 'playwright';
import {Site, type RenderCommand, type RenderUpdate} from './compiled_proto/scout';
import {checked, render, resourceKey} from './sites/yoshimoto';

const origin = 'https://ngk.yoshimoto.co.jp';
const feed = 'https://feed-api.yoshimoto.co.jp/synthetic';
const script = origin + '/assets/js/schedule.js';
const doc = {
    site: Site.Yoshimoto, url: origin + '/schedule/', html: '<title>見本</title>',
    userAgent: 'butai/0.1.0 (+https://github.com/Zagzuz/butai)',
};

async function* commands(html: string, permits: number): AsyncGenerator<RenderCommand> {
    yield {document: {...doc, html}};
    for (let i = 0; i < permits; i++) yield {permit: {}};
}

async function run(html: string, permits = 0) {
    const updates: RenderUpdate[] = [];
    for await (const update of render(commands(html, permits), {signal: AbortSignal.timeout(2000)}))
        updates.push(update);
    return updates;
}

test('only checked public schedules can launch, never a login, opt-out or challenge', async () => {
    for (const name of ['ngk', 'manzaigekijyo', 'morinomiya-manzaigekijyo', 'owaraigekijyo', 'dotonbori'])
        expect(checked({...doc, url: `https://${name}.yoshimoto.co.jp/schedule/`})).toBeTrue();
    for (const invalid of [
        {site: Site.Hanjotei}, {url: origin + '/'}, {url: doc.url + '?day=1'}, {html: ' '},
        {url: 'https://other.yoshimoto.co.jp/schedule/'}, {url: 'http://ngk.yoshimoto.co.jp/schedule/'},
        {userAgent: 'Chrome'}, {userAgent: 'butai/0.1.0'}, {html: 'x'.repeat(2 * 1024 * 1024 + 1)},
    ]) expect(checked({...doc, ...invalid})).toBeFalse();
    const launch = spyOn(chromium, 'launch').mockRejectedValue(new Error('unexpected browser'));
    try {
        for (const html of ['<meta name="robots" content="noindex">', '<title>CAPTCHA</title>',
            '<input type="password">', '<h1>Access denied</h1>'])
            expect(await run(html)).toEqual([{blocked: {}}]);
        expect(launch).not.toHaveBeenCalled();
    } finally {
        launch.mockRestore();
    }
});

test('the resource budget is one slot per approved asset, plus OPTIONS and GET', () => {
    const keys = new Set<string | undefined>();
    for (const name of ['jquery-3.6.0.min', 'jquery.inview.min', 'common', 'moment', 'japanese-holidays.min', 'schedule'])
        keys.add(resourceKey(origin, origin + '/assets/js/' + name + '.js', 'GET', 'Script'));
    keys.add(resourceKey(origin, script + '?v=2', 'GET', 'Script'));
    keys.add(resourceKey(origin, origin + '/assets/css/style.css', 'GET', 'Stylesheet'));
    for (const type of ['XHR', 'Fetch', 'Preflight'])
        for (const method of ['OPTIONS', 'GET']) keys.add(resourceKey(origin, feed, method, type));
    expect(keys.has(undefined)).toBeFalse();
    expect(keys.size).toBe(9);
    for (const type of ['Document', 'Image', 'Font', 'Media', 'WebSocket', 'Ping', 'Other', 'EventSource']) {
        for (const url of [script, feed]) expect(resourceKey(origin, url, 'GET', type)).toBeUndefined();
    }
    for (const url of [origin + '/assets/js/analytics.js', origin + '/ad.js',
        'https://x.com/assets/js/schedule.js', 'https://sub.sboticket.net/assets/js/schedule.js',
        'https://ngk.yoshimoto.co.jp.invalid/assets/js/schedule.js', script.replace('https:', 'http:'),
        script.replace('ngk', 'user@ngk'), script + '?' + 'a'.repeat(4096)])
        expect(resourceKey(origin, url, 'GET', 'Script')).toBeUndefined();
    expect(resourceKey(origin, feed, 'POST', 'Fetch')).toBeUndefined();
    expect(resourceKey(origin, script, 'GET', 'Fetch')).toBeUndefined();
});

test('Chromium pauses every send, rejects duplicates and redirects, and closes on refusal', async () => {
    let status = 200;
    const sent: string[] = [];
    let closed = 0;
    let options: BrowserContextOptions | undefined;
    const browser = {
        newContext: async (opts: BrowserContextOptions) => {
            options = opts;
            const cdp = Object.assign(new EventEmitter(), {
                send: async (action: string, params: {requestId: string}) => {
                    const requestId = params.requestId;
                    sent.push(action + ':' + requestId);
                    if (action === 'Fetch.continueRequest') {
                        cdp.emit('Fetch.requestPaused', {requestId, responseStatusCode: status});
                    }
                },
            });
            return {newPage: async () => ({
                context: () => ({newCDPSession: async () => cdp}),
                goto: async () => {
                    function pause(requestId: string, resourceType: string, url: string, method = 'GET', redirectedRequestId?: string) {
                        cdp.emit('Fetch.requestPaused', {requestId, resourceType, request: {url, method}, redirectedRequestId});
                    }
                    pause('main', 'Document', doc.url);
                    pause('popup', 'Document', doc.url);
                    pause('image', 'Image', origin + '/photo.jpg');
                    pause('redirect', 'Script', script, 'GET', 'previous');
                    pause('js', 'Script', script);
                    pause('duplicate', 'Script', script + '?cache=2');
                    pause('preflight', 'XHR', feed, 'OPTIONS');
                    pause('data', 'XHR', feed + '?test=1');
                    return null;
                },
            })};
        },
        close: async () => { closed++; },
    };
    const launch = spyOn(chromium, 'launch').mockResolvedValue(browser as unknown as Browser);
    try {
        expect(await run(doc.html, 3)).toEqual([
            {resourceUrl: script}, {status: 200}, {resourceUrl: new URL(feed).origin}, {status: 200}, {resourceUrl: new URL(feed).origin}, {status: 200},
        ]);
        expect(options).toMatchObject({userAgent: doc.userAgent, serviceWorkers: 'block', timezoneId: 'Asia/Tokyo'});
        expect(launch.mock.calls[0]?.[0]?.args).toContain('--user-agent=' + doc.userAgent);
        expect(sent.filter(x => x.startsWith('Fetch.failRequest'))).toEqual(
            ['popup', 'image', 'redirect', 'duplicate'].map(id => 'Fetch.failRequest:' + id));
        expect(sent.filter(x => x.startsWith('Fetch.continueRequest'))).toEqual(
            ['js', 'preflight', 'data'].map(id => 'Fetch.continueRequest:' + id));
        sent.length = 0;
        expect(await run(doc.html)).toEqual([{resourceUrl: script}]);
        expect(sent.some(x => x.startsWith('Fetch.continue'))).toBeFalse();
        for (status of [302, 307, 401, 403, 429, 451, 500]) {
            sent.length = 0;
            expect(await run(doc.html, 3)).toEqual([{resourceUrl: script}, {status}]);
            expect(sent).toContain('Fetch.failRequest:js');
            expect(sent.some(x => x.startsWith('Fetch.continueResponse'))).toBeFalse();
        }
        expect(closed).toBe(9);
    } finally {
        launch.mockRestore();
    }
});
