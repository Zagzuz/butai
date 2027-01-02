import type { Venue } from "./src/schedule";

// Coordinates from the operators' access pages and map links, rounded to
// four decimal places. Where only an address is given, use the building.
type Entry = [name: string, city: string, lat: number, lon: number, url: string, closingDate?: string];

const cinemas: Entry[] = [
  ["TOHOシネマズ 泉北", "堺市", 34.4794, 135.5002, "https://www.tohotheater.jp/theater/005/access.html"],
  ["TOHOシネマズ 橿原", "橿原市", 34.5054, 135.7619, "https://www.tohotheater.jp/theater/013/access.html"],
  ["TOHOシネマズ 二条", "京都市", 35.0103, 135.7412, "https://www.tohotheater.jp/theater/023/access.html"],
  ["TOHOシネマズ なんば 本館・別館", "大阪市", 34.6656, 135.5010, "https://www.tohotheater.jp/theater/032/access.html"],
  ["TOHOシネマズ 梅田", "大阪市", 34.7033, 135.5000, "https://www.tohotheater.jp/theater/037/access.html"],
  ["TOHOシネマズ 伊丹", "伊丹市", 34.7812, 135.4240, "https://www.tohotheater.jp/theater/038/access.html"],
  ["TOHOシネマズ 鳳", "堺市", 34.5246, 135.4582, "https://www.tohotheater.jp/theater/045/access.html"],
  ["TOHOシネマズ 西宮OS", "西宮市", 34.7440, 135.3610, "https://www.tohotheater.jp/theater/064/access.html"],
  ["TOHOシネマズ くずはモール", "枚方市", 34.8605, 135.6763, "https://www.tohotheater.jp/theater/072/access.html"],
  ["TOHOシネマズ セブンパーク天美", "松原市", 34.5906, 135.5434, "https://www.tohotheater.jp/theater/086/access.html"],
  ["TOHOシネマズ ららぽーと門真", "門真市", 34.7295, 135.5838, "https://www.tohotheater.jp/theater/088/access.html"],
  ["MOVIX京都", "京都市", 35.0082, 135.7676, "https://www.smt-cinema.com/site/kyoto/"],
  ["MOVIX八尾", "八尾市", 34.6332, 135.6057, "https://www.smt-cinema.com/site/yao/"],
  ["MOVIXあまがさき", "尼崎市", 34.7335, 135.4316, "https://www.smt-cinema.com/site/amagasaki/"],
  ["109シネマズ大阪エキスポシティ", "吹田市", 34.8056, 135.5322, "https://109cinemas.net/osaka-expocity/"],
  ["109シネマズ箕面", "箕面市", 34.8321, 135.4860, "https://109cinemas.net/minoh/"],
  ["109シネマズHAT神戸", "神戸市", 34.6998, 135.2137, "https://109cinemas.net/hatkobe/"],
  ["T・ジョイ梅田", "大阪市", 34.7005, 135.4985, "https://tjoy.jp/t-joy_umeda"],
  ["T・ジョイ京都", "京都市", 34.9829, 135.7525, "https://tjoy.jp/t-joy_kyoto"],
  ["ユナイテッド・シネマ大津", "大津市", 35.0045, 135.8794, "https://www.unitedcinemas.jp/otsu/"],
  ["ローソン・ユナイテッドシネマ岸和田", "岸和田市", 34.4673, 135.3704, "https://www.unitedcinemas.jp/kishiwada/"],
  ["ユナイテッド・シネマ橿原", "橿原市", 34.5293, 135.7970, "https://www.unitedcinemas.jp/kashihara/"],
  ["OSシネマズミント神戸", "神戸市", 34.6944, 135.1939, "https://www.oscinemas.net/cgi-bin/pc/site/det.cgi?tsc=21080"],
  ["OSシネマズ神戸ハーバーランド", "神戸市", 34.6790, 135.1783, "https://www.oscinemas.net/cgi-bin/pc/site/det.cgi?tsc=21120"],
  ["なんばパークスシネマ", "大阪市", 34.6618, 135.5018, "https://www.parkscinema.com/site/namba/"],
  ["大阪ステーションシティシネマ", "大阪市", 34.7029, 135.4943, "https://www.osakastationcitycinema.com/site/oscc/"],
  ["kino cinéma心斎橋", "大阪市", 34.6730, 135.4980, "https://kinocinema.jp/shinsaibashi/"],
  ["kino cinéma神戸国際", "神戸市", 34.6916, 135.1958, "https://kinocinema.jp/kobekokusai/"],
  ["テアトル梅田", "大阪市", 34.7053, 135.4884, "https://ttcg.jp/ttcg_umeda/"],
  ["アースシネマズ姫路", "姫路市", 34.8280, 134.6944, "https://earthcinemas.co.jp/"],
  ["高槻アレックスシネマ", "高槻市", 34.8520, 135.6137, "https://alex-cinemas.com/takatsuki/"],
  ["水口アレックスシネマ", "甲賀市", 34.9769, 136.1694, "https://alex-cinemas.com/minakuti/"],
];

const theaters: Entry[] = [
  ["南座", "京都市", 35.0035, 135.7723, "https://www.shochiku.co.jp/play/theater/minamiza/"],
  ["梅田芸術劇場 メインホール・シアター・ドラマシティ", "大阪市", 34.7084, 135.4990, "https://www.umegei.com/"],
  ["フェスティバルホール", "大阪市", 34.6936, 135.4970, "https://www.festivalhall.jp/"],
  ["兵庫県立芸術文化センター", "西宮市", 34.7436, 135.3558, "https://www1.gcenter-hyogo.jp/"],
  ["なら100年会館", "奈良市", 34.6807, 135.8168, "https://www.nara100.com/"],
  ["国立文楽劇場", "大阪市", 34.6661, 135.5084, "https://www.ntj.jac.go.jp/bunraku/"],
  ["新歌舞伎座", "大阪市", 34.6650, 135.5194, "https://www.shinkabukiza.co.jp/"],
  ["京都劇場", "京都市", 34.9861, 135.7606, "https://www.kyoto-gekijo.com/"],
  ["宝塚大劇場", "宝塚市", 34.8078, 135.3436, "https://kageki.hankyu.co.jp/"],
  ["ロームシアター京都", "京都市", 35.0136, 135.7817, "https://rohmtheatrekyoto.jp/"],
  ["AiiA 2.5 Theater Kobe", "神戸市", 34.7062, 135.1954, "https://aiia-theater.com/", "2027年4月30日"],
  ["心斎橋角座", "大阪市", 34.6744, 135.5025, "https://www.shochikugeino.co.jp/kadoza_category/shinsaibashi/"],
  ["よしもと道頓堀シアター", "大阪市", 34.6684, 135.4999, "https://dotonbori.yoshimoto.co.jp/"],
];

export const directory: Venue[] = [];
for (const [category, entries] of [["cinema", cinemas], ["theater", theaters]] as const) {
  for (const [name_ja, city, lat, lon, official_url, closingDate] of entries) {
    directory.push({
      id: "directory:" + official_url, name_ja, city, lat, lon, category, official_url, closingDate,
      address: "", schedule_url: "", source_url: "", coverage: "link_only", status: "disabled",
      last_success_at: null,
    });
  }
}
