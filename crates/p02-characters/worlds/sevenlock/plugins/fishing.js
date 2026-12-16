export const manifest = {
  format: 'project02.world-plugin.v1',
  id: 'fishing',
  name: 'Fishing',
  summary: 'A rod, the canal, and patience',
  version: '1.0.0',
  icon: 'fish',
  tint: 'cyan',
  wakes: true,
  things: true,
};

const QUAY = 'quay';
const ROD = 'Fishing rod';
const MINUTE = 60 * 1000;
const FISH = [
  {name: 'Perch', enough: 2},
  {name: 'Roach', enough: 1},
  {name: 'Bream', enough: 2},
  {name: 'Tench', enough: 2},
  {name: 'Gudgeon', enough: 1},
];

export function began() {
  world.things.put({place: QUAY, name: ROD, icon: 'fish', tint: 'cyan'});
}

export function used({her, thing}) {
  if (thing.name !== ROD) {
    return null;
  }
  if (frozen(world.time.local())) {
    return 'The canal is frozen, and there is nowhere to cast.';
  }
  if (inWater(her.id)) {
    return 'Your line is already in the water.';
  }

  const now = world.time.now();

  world.rings.set({
    id: her.id,
    at: now + (20 + pick(String(now), 21)) * MINUTE,
    her: her.id,
  });
  return 'You cast your line into the canal.';
}

export function rang({her}) {
  const caught = world.storage.get('caught') ?? {};
  const fish = FISH[pick(String(world.time.now()), FISH.length)];

  if (caught[her] !== undefined) {
    world.things.take({place: QUAY, name: caught[her]});
  }
  world.things.put({place: QUAY, ...fish, kind: 'food', icon: 'fish'});
  world.storage.set('caught', {...caught, [her]: fish.name});
}

export function tells({her}) {
  if (inWater(her.id)) {
    return ['Your line is in the water off the quay.'];
  }

  const fish = world.storage.get('caught')?.[her.id];

  if (world.things.list().some(thing => thing.name === fish)) {
    return [`Your line took a ${fish.toLowerCase()}, and it is on the quay.`];
  }
  return [];
}

function inWater(her) {
  return world.rings.list().some(ring => ring.id === her);
}

function frozen({month}) {
  return month === 1;
}

// FNV-1a, then MurmurHash3's finalizer, so that seeds alike pick apart.
function pick(seed, count) {
  let hash = 0x811c9dc5;

  for (const character of seed) {
    hash = Math.imul(hash ^ character.charCodeAt(0), 0x01000193);
  }
  hash = Math.imul(hash ^ (hash >>> 16), 0x85ebca6b);
  hash = Math.imul(hash ^ (hash >>> 13), 0xc2b2ae35);
  return ((hash ^ (hash >>> 16)) >>> 0) % count;
}
