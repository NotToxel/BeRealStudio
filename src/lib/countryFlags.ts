// Mapping country names and ISO codes to 2-letter alpha-2 codes for universal flag images & vector assets

const COUNTRY_TO_ISO_MAP: Record<string, string> = {
  'united kingdom': 'gb',
  'uk': 'gb',
  'great britain': 'gb',
  'england': 'gb',
  'scotland': 'gb-sct',
  'wales': 'gb-wls',
  'northern ireland': 'gb-nir',
  'united states': 'us',
  'united states of america': 'us',
  'usa': 'us',
  'us': 'us',
  'france': 'fr',
  'germany': 'de',
  'deutschland': 'de',
  'spain': 'es',
  'españa': 'es',
  'italy': 'it',
  'italia': 'it',
  'canada': 'ca',
  'australia': 'au',
  'netherlands': 'nl',
  'holland': 'nl',
  'switzerland': 'ch',
  'belgium': 'be',
  'austria': 'at',
  'portugal': 'pt',
  'sweden': 'se',
  'norway': 'no',
  'denmark': 'dk',
  'finland': 'fi',
  'ireland': 'ie',
  'japan': 'jp',
  'south korea': 'kr',
  'korea': 'kr',
  'china': 'cn',
  'singapore': 'sg',
  'brazil': 'br',
  'brasil': 'br',
  'mexico': 'mx',
  'méxico': 'mx',
  'argentina': 'ar',
  'greece': 'gr',
  'turkey': 'tr',
  'türkiye': 'tr',
  'united arab emirates': 'ae',
  'uae': 'ae',
  'dubai': 'ae',
  'india': 'in',
  'thailand': 'th',
  'vietnam': 'vn',
  'indonesia': 'id',
  'malaysia': 'my',
  'philippines': 'ph',
  'new zealand': 'nz',
  'south africa': 'za',
  'egypt': 'eg',
  'morocco': 'ma',
  'croatia': 'hr',
  'czech republic': 'cz',
  'czechia': 'cz',
  'poland': 'pl',
  'hungary': 'hu',
  'romania': 'ro',
  'bulgaria': 'bg',
  'iceland': 'is',
  'colombia': 'co',
  'chile': 'cl',
  'peru': 'pe',
  'perú': 'pe',
  'hong kong': 'hk',
  'taiwan': 'tw',
  'israel': 'il',
  'saudi arabia': 'sa',
  'qatar': 'qa',
  'kuwait': 'kw',
  'ukraine': 'ua',
  'serbia': 'rs',
  'slovakia': 'sk',
  'slovenia': 'si',
  'estonia': 'ee',
  'latvia': 'lv',
  'lithuania': 'lt',
  'luxembourg': 'lu',
  'monaco': 'mc',
  'malta': 'mt',
  'cyprus': 'cy',
  'new caledonia': 'nc',
  'puerto rico': 'pr',
  'costa rica': 'cr',
  'panama': 'pa',
  'panamá': 'pa',
  'uruguay': 'uy',
  'ecuador': 'ec',
};

const isoCodes = `
  AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ
  BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ BR BS BT BV BW BY BZ
  CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ
  DE DJ DK DM DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR
  GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GS GT GU GW GY
  HK HM HN HR HT HU ID IE IL IM IN IO IQ IR IS IT JE JM JO JP
  KE KG KH KI KM KN KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY
  MA MC MD ME MF MG MH MK ML MM MN MO MP MQ MR MS MT MU MV MW MX MY MZ
  NA NC NE NF NG NI NL NO NP NR NU NZ OM
  PA PE PF PG PH PK PL PM PN PR PS PT PW PY QA RE RO RS RU RW
  SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX SY SZ
  TC TD TF TG TH TJ TK TL TM TN TO TR TT TV TW TZ
  UA UG UM US UY UZ VA VC VE VG VI VN VU WF WS YE YT ZA ZM ZW
`.trim().split(/\s+/);
const names = new Intl.DisplayNames(['en'], { type: 'region' });
export const countries = isoCodes.map((code) => ({ code, name: names.of(code) ?? code }))
  .sort((a, b) => a.name.localeCompare(b.name));

const regionNames = new Map(countries.map(({code,name}) => [code.toLowerCase(), name]));
regionNames.set('hk', 'Hong Kong');
regionNames.set('mo', 'Macao');
for (const [code, name] of regionNames) COUNTRY_TO_ISO_MAP[name.toLowerCase()] = code;

export function countryLabel(value?: string): string {
  const name = value?.trim() ?? '';
  return regionNames.get(getCountryIsoCode(name)) ?? name;
}

export function getCountryIsoCode(countryNameOrCode?: string): string {
  if (!countryNameOrCode) return '';
  const clean = countryNameOrCode.toLowerCase().trim();
  
  if (Object.hasOwn(COUNTRY_TO_ISO_MAP, clean)) {
    return COUNTRY_TO_ISO_MAP[clean];
  }
  
  if (clean.length === 2 && /^[a-z]{2}$/.test(clean)) {
    return clean;
  }

  return '';
}

export function getCountryFlagImgUrl(countryNameOrCode?: string): string {
  const code = getCountryIsoCode(countryNameOrCode);
  if (!code) return '';
  // High-res crisp vector flag PNG (FlagCDN)
  return `https://flagcdn.com/w40/${code.toLowerCase()}.png`;
}
