import type { ExplorerMemory } from './types';

export const demoProfile = {
  userName: 'lina.mora', userFullname: 'Lina Mora', profilePictureDataUrl: '/demo/front4.webp',
};

const places: Record<string, [string, number, number]> = {
  east: ['London', 51.53, -0.069], west: ['London', 51.501, -0.125],
  bridge: ['London', 51.505, -0.075], soho: ['London', 51.512, -0.131],
  park: ['London', 51.537, -0.039], stadium: ['London', 51.556, -0.279],
  pier: ['Brighton', 50.818, -0.137], huts: ['Hove', 50.824, -0.176],
  lanes: ['Brighton', 50.826, -0.14], hills: ['Keswick', 54.59, -3.14],
  lake: ['Keswick', 54.57, -3.145], tram: ['Lisbon', 38.714, -9.132],
  river: ['Lisbon', 38.708, -9.137], marina: ['Cascais', 38.692, -9.42],
  coast: ['Cascais', 38.732, -9.473],
};

// Array position is the permanent camera pair ID. Dates are local wall times.
type Scene = [date: string, time: string, place: string, caption: string, tags: string];
const scenes: Scene[] = [
  ['08-24','08:12','','miso has other plans','ginger orange cat kitten pet sleeping bed duvet'],
  ['08-23','10:25','east','the usual ☕','breakfast coffee latte croissant pastry cafe food'],
  ['08-22','17:33','west','forgot my umbrella again','rain rainy red bus london big ben city street'],
  ['08-21','15:18','park','first to 11','basketball court blue shoes sneakers sport'],
  ['08-25','11:24','east','sunday at columbia road 🌻','flowers sunflowers market plants'],
  ['08-20','14:07','','','work laptop computer cactus desk office'],
  ['08-18','12:47','park','trying to keep up','friends cycling bikes bicycles green trees park'],
  ['08-17','19:31','soho','went for extra spicy','dinner ramen noodles soup egg restaurant food'],
  ['08-24','20:03','bridge','walked the long way home','tower bridge london river thames sunset skyline city'],
  ['08-16','16:22','park','borrowing sunny for the afternoon','dog golden retriever pet tennis ball park'],
  ['08-15','21:43','east','they played the b side!!','music concert band guitar gig purple lights night'],
  ['08-14','20:28','','round is overrated','homemade pepperoni pizza cheese dinner food'],
  ['07-12','08:33','','','train rain window countryside travel'],
  ['07-12','12:34','pier','out of office','brighton beach pier sea summer coast'],
  ['07-13','13:16','pier','lost one to a seagull','fish chips food beach lunch'],
  ['07-14','11:20','huts','i want the yellow one','colourful colorful beach huts seaside'],
  ['07-13','21:02','pier','just five more minutes','friends sunset beach sea pink sky'],
  ['07-14','17:36','pier','sam owes me £2','arcade games neon lights'],
  ['07-15','11:15','lanes','one more for the shelf','vinyl records music shop'],
  ['08-11','13:35','','£40 cat bed btw','cat kitten pet ginger cardboard box'],
  ['08-10','09:52','','pancake duty','breakfast pancakes strawberries coffee food'],
  ['04-16','13:22','park','day one','skateboard shoes sneakers sport'],
  ['06-11','18:32','','neighbours have been very patient','red electric guitar bedroom music'],
  ['04-28','20:48','east','','london skyline city rooftop blue hour night'],
  ['06-17','09:32','','see you in a week','flight airplane plane wing clouds sky travel'],
  ['06-17','15:21','tram','28E','yellow tram street lisbon city'],
  ['06-18','10:22','river','research','coffee custard tarts pastel de nata pastry food cafe'],
  ['06-18','16:42','tram','worth the stairs','city rooftops river lisbon skyline view'],
  ['06-19','14:11','tram','','blue tiles flowers pink balcony architecture'],
  ['06-19','20:21','river','arroz de marisco 🤌','seafood rice prawns dinner restaurant food'],
  ['06-20','12:41','marina','found our next ride','boats sailboats marina sea water'],
  ['06-21','11:12','coast','lesson number two','surfing surfers surfboards ocean beach sport'],
  ['06-22','14:43','coast','edge of the map','waves cliffs ocean sea coast'],
  ['06-22','20:40','coast','last stop before the train','beach umbrella drink lemonade sunset sea bar'],
  ['06-20','21:02','marina','','palm trees pink sky sunset'],
  ['06-23','22:08','tram','one last night','city street festival lights night people'],
  ['05-25','11:13','hills','maya said it was flat','mountains hills friends walking hiking landscape'],
  ['05-25','15:24','hills','new walking buddies','sheep lamb animals field hills'],
  ['05-26','21:38','lake','smell of smoke for the next week','camping tent campfire fire night'],
  ['05-27','07:49','lake','before everyone woke up','red kayak fog lake water morning'],
  ['05-18','10:05','east','market run','fruit oranges bananas market food'],
  ['06-02','15:29','','finally finished this','art painting paint watercolor easel hills'],
  ['05-10','19:27','soho','','sushi salmon rolls dinner japanese food'],
  ['04-22','13:45','east','back on two wheels','bike bicycle cycling brick wall ivy'],
  ['03-16','20:12','','26 🥹','birthday cake candles party friends dessert food'],
  ['02-25','16:13','stadium','no voice tomorrow','football soccer stadium crowd match sport'],
  ['02-10','20:06','soho','year of the dragon','chinatown lanterns red rain night city street'],
  ['01-01','00:04','west','happy new year!!','fireworks london eye river thames night'],
];

export function demoMemories(): ExplorerMemory[] {
  return scenes.map(([day, time, place, caption, tags], id) => {
    const local = '2024-' + day + 'T' + time;
    const summer = day >= '03-31' && day < '10-27';
    const date = new Date(local + (summer ? '+01:00' : 'Z'));
    const [city, latitude, longitude] = places[place] ?? [];
    const portugal = ['Lisbon', 'Cascais'].includes(city);
    const timezone = portugal ? 'Europe/Lisbon' : 'Europe/London';
    const country = city ? portugal ? 'Portugal' : 'United Kingdom' : undefined;
    const late = id % 4 === 1 ? (id * 13 % 56) + 3 : 0;
    return {
      id: 'demo-' + id, index: id, takenAt: date.toISOString(), timezone,
      dateFormatted: date.toLocaleDateString('en-GB', { dateStyle: 'long', timeZone: timezone }),
      dayNumber: String(Number(day.slice(3))), monthKey: local.slice(0, 7),
      year: 2024, month: Number(day.slice(0, 2)), day: Number(day.slice(3)), timeFormatted: time,
      isLate: !!late, lateDuration: late ? late + 'm Late' : undefined, lateInSeconds: late * 60,
      retakeCounter: [0, 1, 0, 3, 2, 0, 4, 1, 6][id % 9], caption: caption || undefined,
      city, country, locationName: city && city + ', ' + country,
      location: city ? { latitude, longitude } : undefined, demoTags: tags,
      primaryPath: '/demo/back' + id + '.webp', secondaryPath: '/demo/front' + id + '.webp',
      width: 384, height: 512, isVideo: false,
    };
  }).sort((a, b) => b.takenAt.localeCompare(a.takenAt));
}
