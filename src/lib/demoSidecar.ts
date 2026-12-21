import type { ExplorerMemory } from './types';
import type { Library, Social } from './morphe';
import { demoProfile } from './demoScenes';

const names = [
  'Maya Chen', 'Sam Rivera', 'Alex Bell', 'Nora Patel', 'Eli Park', 'Jo Silva',
  'Riley Harper', 'Imani Cole', 'Robin Tan', 'Leo Costa', 'Ava Lewis', 'Theo Cruz',
  'Lena Nguyen', 'Finn Ellis', 'Sofia Rossi', 'Kai Lee', 'Ines Moreau', 'Noah West',
  'Ada Woods', 'Ben Kim', 'Zoe Martin', 'Jules Gray', 'Aria Singh', 'Owen Hall',
];
const handles = [
  'mayac', 'sam.riv', 'albell', 'nora.p', 'elipark', 'jo.silva', 'riles', 'imani.c',
  'robin.t', 'leocosta', 'avaleigh', 'theoc', 'lena.n', 'finnellis', 'sofiar', 'kai.lee',
  'ines.m', 'noahwest', 'adaw', 'ben.kim', 'zoem', 'jules.g', 'aria.s', 'owenhall',
];
const friends = names.map((friendFullname, i) => ({
  friendFullname, friendUsername: handles[i], createdAt: new Date(Date.UTC(2021, i, i + 2)).toISOString(),
}));

// Columns are friends, rows are their saved expressions. Pick the expression per
// post instead of assigning the same pose to everyone who used a given emoji.
const expressions = [
  ['😃','⚡','😍','😂','⚡','😂','⚡'], ['😃','⚡','😍','😂','😮','😮','😍'],
  ['😃','⚡','😍','😂','⚡','😂','👍'], ['😃','⚡','😍','😂','😍','⚡','😃'],
  ['⚡','⚡','😂','😃','😃','⚡','😂'], ['⚡','😂','😮','😃','😃','⚡','😍'],
  ['⚡','👍','⚡','😃','😃','⚡','😮'], ['⚡','😍','😃','😃','😮','😂','😍'],
];
const avatars = [5,6,6,4,4,1,4,2];
export function demoPortraitUrl(user: string, reaction?: string) {
  const id = handles.indexOf(user);
  if (id < 0 || id >= avatars.length) return undefined;
  return reaction || '/demo/react' + id + '-' + avatars[id] + '.webp';
}

// One thread per camera pair. Reaction codes are friend index + portrait index.
// An unnumbered line is a reply from Lina.
type Thread = [reactions: string, ...comments: string[]];
const threads: Thread[] = [
  ['00 16 71 52','1:did he ever use the bed','only the box it came in 😭','7:please give him a little forehead kiss'],
  ['31 62 01 21','3:save me the seat by the window pls','already got your flat white'],
  ['24 41','2:you literally left it by my door','oh THAT’S where it is'],
  ['61 14 43','6:rematch. that last one was out','1:it was absolutely in mate'],
  ['54 34 01 26 73','0:are the dahlias back yet?','yes!! got you the pink ones','3:can you grab some eucalyptus too','7:the woman in the last stall does two bunches for a tenner'],
  [''],
  ['63 53 05','6:we stopped twice for you 😭','the chain came off AGAIN','0:that bike needs a holiday'],
  ['04 15 33 52','1:how bad is extra spicy','i can hear colours','5:your face in the corner hahaha'],
  ['72 22 44 56','10:send me this one without your head in it pls','rude but ok x','2:the sky was ridiculous tonight'],
  ['71 02 16 64','8:he’ll pretend he hasn’t been fed','too late','8:lina 😭'],
  ['36 55 43 13','3:i can see my arm!!','4:did you get a video of the encore?','only 7 seconds and it’s mostly nora singing'],
  ['35 04 61','19:did the dough survive the train','just about. look at that corner'],
  ['00 10 50','1:coach c?','yep last table on the left'],
  ['54 73 63','15:how is it sunny there it’s pouring here'],
  ['05 13 23 42 75','1:one chip? it took half my lunch','0:the scream 💀'],
  ['26 31','20:yellow for you pink for me'],
  ['56 22 76 44','5:can we just miss the train','next one’s 10:12 👀'],
  ['14 65 51','1:i paid for air hockey!!','you used my coins sam','6:he did this to me too'],
  ['40 11 26 60','4:check the crate under the counter for that sade record','found it for £8!!'],
  ['16 05 71 42','1:send the bed back and keep the packaging','he’s been in there since breakfast'],
  ['01 35 62','18:you said you weren’t a morning person','these took until 10'],
  ['66 03 43','6:bend your knees a bit more','11:helmet next time please'],
  ['55 61 45','4:please tell me you tuned it this time','i have an app now thank u'],
  ['72 20'],
  ['32 54 14','16:text when you land i’ll meet you outside arrivals'],
  ['52 44 76','5:did you get on at the first stop?','yes and still had to stand lol'],
  ['04 31 11 51','16:how many are we on now','these are number 5 and 6','3:i expect a full ranking'],
  ['64 76 22','12:how many steps today','18k and we haven’t had dinner'],
  ['56 26','14:these are the tiles i was telling you about!!'],
  ['34 04 61','9:did you go to the little place by the ferry?','yes! booked it again for sunday'],
  ['15 65 51 70','1:perfect i have £3.40 to put towards it'],
  ['66 73 43 05','5:did you stand up this time','for a solid two seconds','6:counts'],
  ['74 44 22','13:that water looks freezing','can confirm'],
  ['56 02 62','16:don’t forget the last one leaves at 9','running now'],
  ['72 32'],
  ['55 36 12','5:already miss this street','16:come back for the festival next june 🤍'],
  ['05 65 25 43','0:i said the FIRST bit was flat','0:in my defence it was flat on the map','12:how far have you got','we can still see the car'],
  ['71 14 53','17:the little one 🥹'],
  ['06 42 30','0:my jacket still smells from last year','23:did the marshmallows make it','sam sat on the bag'],
  ['00 46 66','2:you got in that water at SEVEN?','technically i stayed in the boat'],
  [''],
  ['02 56 71 26','0:wait is that our walk in keswick?','yes minus the four hours of rain','21:i’d buy a print of this'],
  ['04 31','22:please tell me they still do the salmon set'],
  ['61 45 13','6:finally fixed that chain then?','for now 🤞'],
  ['34 12 72 56 43 26 64 02','3:birthday girl 🤍','5:you have icing in your hair btw','thank you for making it jo 😭','7:save me a slice i’m 5 mins away','1:best sponge you’ve made yet'],
  ['63 14 55','6:which block are you in','112 just behind the goal','9:what a finish'],
  ['26 76 11','0:meet us under the big lanterns','maya that’s the entire street'],
  ['36 53 12 73 44 22','7:happy new year lin!!','4:we can hear these from the flat','love you lot ❤️'],
];
const soundtrack: Record<number, string> = {
  1: 'The Sweetest Taboo · Sade', 6: 'Keep Moving · Jungle', 10: 'Bags · Clairo',
  12: 'Seaside · The Kooks', 16: 'Pink + White · Frank Ocean', 18: 'Smooth Operator · Sade',
  22: 'Dreams · Fleetwood Mac', 24: 'Lisztomania · Phoenix', 33: 'Sunset Lover · Petit Biscuit',
  35: 'Lisboa · ANAVITÓRIA', 41: 'Bloom · The Paper Kites', 44: 'Dancing Queen · ABBA',
};

export function populateDemoSidecar(memories: ExplorerMemory[]): Library {
  const events: Social[] = [];
  const seenDays = new Set<string>();
  for (const memory of [...memories].reverse()) {
    const i = memory.index;
    const [codes, ...lines] = threads[i];
    const at = (minutes: number) => new Date(Date.parse(memory.takenAt) + minutes * 60000).toISOString();
    const social: Social = {
      id: memory.id, takenAt: memory.takenAt, postedAt: at(1),
      isMain: !seenDays.has(memory.dateFormatted),
      visibility: [i === 8 || i === 27 ? 'public' : i % 5 === 3 ? 'friends-of-friends' : 'friends'],
      music: soundtrack[i],
      comments: lines.map((line, j) => {
        const author = /^(\d+):/.exec(line);
        return {
          username: author ? handles[Number(author[1])] : demoProfile.userName,
          text: line.slice(author?.[0].length ?? 0), postedAt: at(4 + i % 9 + j * (3 + i % 7) + j * j),
        };
      }),
      realmojis: codes ? codes.split(' ').map((code, j) => {
        const [friend, pose] = code.split('').map(Number);
        return {
          username: handles[friend], emoji: expressions[friend][pose],
          url: '/demo/react' + friend + '-' + pose + '.webp',
          postedAt: at(2 + i % 5 + j * (j + 3)),
        };
      }) : [],
    };
    seenDays.add(memory.dateFormatted);
    events[i] = memory.social = social;
  }
  return { folder: 'Demo sidecars', original: 'Demo archive', matched: memories.length, retained: 0, added: 0, events, friends };
}
