import {expect, test, spyOn} from 'bun:test';
import {chromium, type Browser, type BrowserContextOptions, type Route} from 'playwright';
import {ScrapeError, ScrapeResponse, Site} from './compiled_proto/scout';
import {scraping} from './server';
import {scrape} from './sites/hanjotei';

const request = {
    site: Site.Hanjotei,
    url: 'https://www.hanjotei.jp/',
    html: '<title>合成</title>',
    userAgent: 'butai/0.1.0 (+https://github.com/Zagzuz/butai)',
};

test('rejects missing documents, unrelated origins and invalid identities before launch', async () => {
    for (const invalid of [{html: ''}, {url: 'https://sample.invalid/'}, {userAgent: 'anonymous'}]) {
        await expect(scrape({...request, ...invalid})).rejects.toThrow('checked Hanjotei');
    }
    expect(await scraping({...request, site: Site.UNRECOGNIZED})).toEqual({unsupported: {}});
});

test('navigation failures reach the RPC response and the browser always closes', async () => {
    let closed = false;
    let options: BrowserContextOptions | undefined;
    let navigate = async (): Promise<unknown> => { throw new Error('navigation failed'); };
    let intercept!: (route: Route) => Promise<void>;
    const frame = {};
    const context = {
        route: async (_pattern: string, handler: typeof intercept) => { intercept = handler; },
        newPage: async () => ({
            context: () => context, mainFrame: () => frame, goto: () => navigate(), url: () => request.url,
        }),
    };
    const browser = {
        newContext: async (opts: BrowserContextOptions) => { options = opts; return context; },
        close: async () => { closed = true; },
    };
    const launch = spyOn(chromium, 'launch').mockResolvedValue(browser as unknown as Browser);
    try {
        const result = await scraping(request);
        const decoded = ScrapeResponse.decode(ScrapeResponse.encode(result).finish());
        expect(decoded.error).toBe(ScrapeError.ParseFailure);
        expect(decoded.success).toBeUndefined();
        expect(closed).toBeTrue();
        expect(options).toMatchObject({offline: true, serviceWorkers: 'block', userAgent: request.userAgent});

        let delivered = '';
        let aborted = 0;
        const route = {
            request: () => ({url: () => request.url, isNavigationRequest: () => true, frame: () => frame}),
            fulfill: async ({body}: {body: string}) => { delivered = body; },
            abort: async () => { aborted++; },
        } as unknown as Route;
        navigate = async () => {
            await intercept(route);
            await intercept(route);
            return {ok: () => true};
        };
        expect(await scraping(request)).toEqual({success: {}});
        expect(delivered).toBe(request.html);
        expect(aborted).toBe(1);
        navigate = async () => null;
        expect(await scraping(request)).toEqual({error: ScrapeError.ParseFailure});
    } finally {
        launch.mockRestore();
    }
});
