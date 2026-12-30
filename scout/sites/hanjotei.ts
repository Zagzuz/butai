import {chromium, type Page} from 'playwright';
import type {ScrapeRequest} from '../compiled_proto/scout';

const origin = 'https://www.hanjotei.jp';

// The engine handles all HTTP and redirects. Only the first document is
// fulfilled here. Scripts, popups and embedded resources cannot fetch URLs.
async function navigate(page: Page, {url, html}: ScrapeRequest) {
    let delivered = false;
    await page.context().route('**/*', async route => {
        const request = route.request();
        if (delivered || request.url() !== url || !request.isNavigationRequest()
            || request.frame() !== page.mainFrame()) {
            await route.abort();
            return;
        }
        delivered = true;
        await route.fulfill({
            status: 200,
            contentType: 'text/html; charset=utf-8',
            headers: {'Content-Security-Policy': "default-src 'none'; sandbox"},
            body: html,
        });
    });
    const response = await page.goto(url, {waitUntil: 'domcontentloaded'});
    if (!delivered || !response?.ok() || page.url() !== url) {
        throw new Error('Hanjotei navigation failed');
    }
}

export async function scrape(request: ScrapeRequest) {
    if (new URL(request.url).origin !== origin || !request.html.trim()
        || !/^butai\/[\w.+-]+ \(\+https:\/\/github\.com\/Zagzuz\/butai\)$/.test(request.userAgent)) {
        throw new Error('Expected a checked Hanjotei document');
    }
    const browser = await chromium.launch({
        executablePath: process.env.BUTAI_CHROME_PATH,
        args: [
            `--user-agent=${request.userAgent}`,
            '--host-resolver-rules=MAP * ~NOTFOUND',
            '--proxy-server=http://127.0.0.1:0',
            '--proxy-bypass-list=<-loopback>',
        ],
    });
    try {
        const context = await browser.newContext({
            userAgent: request.userAgent,
            offline: true,
            serviceWorkers: 'block',
            javaScriptEnabled: false,
        });
        await navigate(await context.newPage(), request);
    } finally {
        await browser.close();
    }
}
