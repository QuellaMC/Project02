// The Barge: the packet barge Heron, which comes up the locks on Thursday
// mornings and leaves the post and things from the Lower Reach at the quay,
// taking away what is left of the week before. While the canal is frozen,
// no boat comes. What it brings is picked by the day it comes.
//
// It keeps, in world.storage, `came`: when the Heron last came, in
// milliseconds since the epoch. Its one ring, `heron`, is for everyone
// living there, set for the next Thursday at ten in the morning.

export const manifest = {
  format: 'project02.world-plugin.v1',
  id: 'barge',
  name: 'The Barge',
  summary: 'The packet barge, on Thursdays',
  version: '1.0.0',
  icon: 'box',
  tint: 'brown',
  wakes: true,
  things: true,
};

const WEDNESDAY = 3;
const THURSDAY = 4;
const QUAY = 'quay';
const SACK = 'Sack of post';
// What the Heron brings up from the Lower Reach to eat and drink, each
// enough for a few times, and the loads it brings them in, one a week.
const ORANGES = {name: 'Oranges', kind: 'food', enough: 4};
const SALT_HERRING = {name: 'Salt herring', kind: 'food', enough: 3};
const DRIED_FIGS = {name: 'Dried figs', kind: 'food', enough: 4};
const SMOKED_SAUSAGE = {name: 'Smoked sausage', kind: 'food', enough: 3};
const BLACK_TEA = {name: 'Black tea', kind: 'drink', enough: 4};
const RED_WINE = {name: 'Red wine', kind: 'drink', enough: 3};
const LOADS = [
  [ORANGES, BLACK_TEA],
  [SALT_HERRING, DRIED_FIGS, BLACK_TEA],
  [SMOKED_SAUSAGE, RED_WINE],
  [ORANGES, SALT_HERRING, RED_WINE],
  [DRIED_FIGS, SMOKED_SAUSAGE, BLACK_TEA],
];

export function began() {
  awaitHeron();
}

// Thursday morning: unless the canal is frozen, the Heron takes away what is
// left of last week's and leaves this week's at the quay.
export function rang() {
  const today = world.time.local();

  awaitHeron();
  if (frozen(today)) {
    return;
  }
  for (const {place, name} of world.things.list()) {
    world.things.take({place, name});
  }
  world.things.put({place: QUAY, name: SACK, kind: 'letter'});
  for (const good of cargoOf(today).load) {
    world.things.put({place: QUAY, ...good});
  }
  world.storage.set('came', world.time.now());
}

export function tells() {
  const today = world.time.local();
  const came = world.storage.get('came');

  if (came !== null && dateOf(world.time.local(came)) === dateOf(today)) {
    const goods = cargoOf(today).load.map(good => good.name.toLowerCase());

    return [
      `The Heron came up from the Lower Reach this morning and left the post, ${inWords(goods)} on the quay.`,
    ];
  }
  if (frozen(today)) {
    return ['The canal is frozen, and no boat comes up or down.'];
  }
  if (today.weekday === WEDNESDAY) {
    return ['The Heron is due tomorrow.'];
  }
  return [];
}

// She opens the sack of post: what the Heron brought in it when it came.
export function used({thing}) {
  if (thing.name !== SACK) {
    return null;
  }

  const {letters, unaddressed} = cargoOf(
    world.time.local(world.storage.get('came')),
  );

  return unaddressed
    ? `There are ${letters} letters in the sack, and one of them has no street on it.`
    : `There are ${letters} letters in the sack.`;
}

// Its ring for the next Thursday at ten in the morning.
function awaitHeron() {
  world.rings.set({
    id: 'heron',
    at: world.time.next({hour: 10, minute: 0, weekdays: [THURSDAY]}),
  });
}

// What the Heron brings on a day of the world's calendar: its load, how many
// letters are in the sack, and whether, now and then, one has no street on
// it.
function cargoOf(day) {
  const date = dateOf(day);

  return {
    load: LOADS[pick(`load ${date}`, LOADS.length)],
    letters: 20 + pick(`letters ${date}`, 31),
    unaddressed: pick(`no street ${date}`, 5) === 0,
  };
}

// Whether the canal is frozen: through the heart of winter, the world's
// January.
function frozen({month}) {
  return month === 1;
}

// A day of the world's calendar as text: 212-3-21.
function dateOf({year, month, day}) {
  return `${year}-${month}-${day}`;
}

// Names in a sentence: oranges, salt herring and red wine.
function inWords(names) {
  return `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`;
}

// A whole number from 0 to below `count`, always the same for the same
// `seed`, a text, and as if by chance from one seed to the next: the text
// hashed (FNV-1a), then its bits mixed as MurmurHash3 ends a hash, so that
// seeds alike pick apart.
function pick(seed, count) {
  let hash = 0x811c9dc5;

  for (const character of seed) {
    hash = Math.imul(hash ^ character.charCodeAt(0), 0x01000193);
  }
  hash = Math.imul(hash ^ (hash >>> 16), 0x85ebca6b);
  hash = Math.imul(hash ^ (hash >>> 13), 0xc2b2ae35);
  return ((hash ^ (hash >>> 16)) >>> 0) % count;
}
