import * as hanjotei from './hanjotei.ts';

export const sites: Record<string, { scrape: () => Promise<unknown> }> = {
    'https://hanjotei.co.jp/': hanjotei,
};
