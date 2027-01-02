import {EventEmitter, on} from 'node:events';
import {chromium, type Page} from 'playwright';
import {Site, type RenderCommand, type RenderUpdate, type ScrapeRequest} from '../compiled_proto/scout';
import {readSchedule} from './schedule';

const halls = ['ngk', 'manzaigekijyo', 'morinomiya-manzaigekijyo', 'owaraigekijyo', 'dotonbori'];
const feed = 'https://feed-api.yoshimoto.co.jp';
const scripts = new Set([
    '/assets/js/jquery-3.6.0.min.js', '/assets/js/jquery.inview.min.js',
    '/assets/js/common.js', '/assets/js/moment.js',
    '/assets/js/japanese-holidays.min.js', '/assets/js/schedule.js',
]);
const maxResources = scripts.size + 3;
const deadline = 210_000;

export function checked(doc: ScrapeRequest): boolean {
    return doc.site === Site.Yoshimoto
        && halls.some(hall => doc.url === `https://${hall}.yoshimoto.co.jp/schedule/`)
        && !!doc.html.trim() && Buffer.byteLength(doc.html) <= 2 * 1024 * 1024
        && /^butai\/\d+\.\d+\.\d+ \(\+https:\/\/github\.com\/Zagzuz\/butai\)$/.test(doc.userAgent);
}

// A version query never creates another slot. The engine checks hall assets
// against robots including their query. Only the origin leaves Scout for feed leases.
export function resourceKey(origin: string, raw: string, method: string, type: string): string | undefined {
    if (raw.length > 4096) return;
    const url = URL.parse(raw);
    if (!url || url.username || url.password || url.protocol !== 'https:') return;
    if (url.origin === feed) {
        if (type !== 'XHR' && type !== 'Fetch' && type !== 'Preflight') return;
        if (method === 'OPTIONS' || method === 'GET') return method;
    }
    if (url.origin !== origin || method !== 'GET') return;
    if (type === 'Script' && scripts.has(url.pathname)) return url.pathname;
    if (type === 'Stylesheet' && url.pathname === '/assets/css/style.css') return url.pathname;
}

function refused(html: string) {
    return /<meta\b(?=[^>]*\b(?:robots|butai)\b)[^>]*\b(?:noindex|none)\b/i.test(html)
        || /<(?:title|h1)\b[^>]*>[^<]*(?:access denied|captcha|just a moment|アクセス制限)/i.test(html)
        || /<input\b[^>]*type\s*=\s*['"]?password/i.test(html);
}

const policy = [
    "default-src 'none'", "base-uri 'self'", "form-action 'none'",
    "sandbox allow-scripts allow-same-origin", "script-src 'self' 'unsafe-inline'",
    "style-src 'self' 'unsafe-inline'", `connect-src ${feed}`,
].join('; ');

type Resource = {id: string, url: string};

// CDP pauses OPTIONS as well as GET. Never read request headers, request bodies
// or response payloads. Deny redirects before Chromium can follow Location.
export async function* navigate(page: Page, doc: ScrapeRequest, commands: AsyncIterator<RenderCommand>,
                                signal: AbortSignal): AsyncGenerator<RenderUpdate> {
    const cdp = await page.context().newCDPSession(page);
    const origin = new URL(doc.url).origin;
    const queue = new EventEmitter();
    const events = on(queue, 'item', {signal}) as AsyncIterable<[Resource | RenderUpdate | null]>;
    const done = () => queue.emit('item', null);
    let delivered = false;
    const seen = new Set<string>();
    let active: {id: string, finish: (status: number) => void} | undefined;
    const fail = (requestId: string) => cdp.send('Fetch.failRequest', {requestId, errorReason: 'BlockedByClient'});
    cdp.on('Fetch.requestPaused', event => {
        const {requestId: id, resourceType, responseStatusCode, responseErrorReason} = event;
        if (responseStatusCode !== undefined || responseErrorReason) {
            if (active?.id === id) active.finish(responseStatusCode ?? 0);
            else void fail(id).catch(done);
            return;
        }
        const {url, method} = event.request;
        const key = resourceKey(origin, url, method, resourceType);
        if (!delivered && resourceType === 'Document' && method === 'GET' && url === doc.url) {
            delivered = true;
            void cdp.send('Fetch.fulfillRequest', {
                requestId: id, responseCode: 200,
                responseHeaders: [
                    {name: 'Content-Type', value: 'text/html; charset=utf-8'},
                    {name: 'Content-Security-Policy', value: policy},
                    {name: 'X-DNS-Prefetch-Control', value: 'off'},
                ],
                body: Buffer.from(doc.html).toString('base64'),
            }).catch(done);
        } else if (delivered && !event.redirectedRequestId && key && !seen.has(key)
                   && seen.size < maxResources) {
            seen.add(key);
            queue.emit('item', {id, url: key === 'GET' || key === 'OPTIONS' ? feed : url});
        } else {
            void fail(id).catch(done);
        }
    });
    await cdp.send('Fetch.enable', {patterns: [{urlPattern: '*'}]});
    // Let the page finish its initial requests before trusting an empty-month marker.
    void page.goto(doc.url, {waitUntil: 'networkidle', timeout: deadline}).then(async response => {
        if (!delivered || !response?.ok() || page.url() !== doc.url) return done();
        const result = await readSchedule(page);
        queue.emit('item', result);
    }).catch(done);

    for await (const [item] of events) {
        if (!item || signal.aborted) return;
        if (!('id' in item)) {
            if (page.url() === doc.url) yield item;
            return;
        }
        const {id, url}: Resource = item;
        yield {resourceUrl: url};
        const command = await commands.next();
        if (command.done || !command.value.permit || signal.aborted) return;
        const received = Promise.withResolvers<number>();
        active = {id, finish: received.resolve};
        const cancel = () => received.resolve(0);
        signal.addEventListener('abort', cancel, {once: true});
        await cdp.send('Fetch.continueRequest', {requestId: id, interceptResponse: true});
        const status = await received.promise;
        signal.removeEventListener('abort', cancel);
        active = undefined;
        yield {status};
        if (status < 200 || status >= 300 || signal.aborted) {
            await fail(id);
            return;
        }
        await cdp.send('Fetch.continueResponse', {requestId: id});
    }
}

export async function* render(input: AsyncIterable<RenderCommand>, context: {signal: AbortSignal}) {
    const commands = input[Symbol.asyncIterator]();
    const first = await commands.next();
    if (first.done) return;
    const doc = first.value.document;
    if (!doc || !checked(doc) || context.signal.aborted) return;
    if (refused(doc.html)) {
        yield {blocked: {}};
        return;
    }
    const signal = AbortSignal.any([context.signal, AbortSignal.timeout(deadline)]);
    const browser = await chromium.launch({
        executablePath: process.env.BUTAI_CHROME_PATH,
        args: [
            `--user-agent=${doc.userAgent}`, '--no-proxy-server', '--disable-background-networking',
            '--disable-quic', '--force-webrtc-ip-handling-policy=disable_non_proxied_udp',
            `--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE ${new URL(doc.url).hostname}, EXCLUDE ${new URL(feed).hostname}`,
        ],
    });
    const close = () => void browser.close().catch(() => {});
    signal.addEventListener('abort', close, {once: true});
    try {
        const ctx = await browser.newContext({
            userAgent: doc.userAgent, timezoneId: 'Asia/Tokyo', locale: 'ja-JP',
            serviceWorkers: 'block', acceptDownloads: false,
        });
        if (!signal.aborted) yield* navigate(await ctx.newPage(), doc, commands, signal);
    } catch {
        // Browser errors may contain private request metadata.
        return;
    } finally {
        signal.removeEventListener('abort', close);
        await browser.close();
    }
}
