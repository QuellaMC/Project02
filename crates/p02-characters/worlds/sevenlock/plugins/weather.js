// Weather: how it is outside in Sevenlock now. The season says what the
// weather can be, the world's date picks the day's weather among it, and the
// hour words it for the part of the day, so that a day reads the same
// whenever it is read. It keeps nothing.

export const manifest = {
  format: 'project02.world-plugin.v1',
  id: 'weather',
  name: 'Weather',
  summary: 'The sky over Sevenlock',
  version: '1.0.0',
  icon: 'cloud',
  tint: 'blue',
};

// Each weather a day can have, as it is in each part of the day. In the heart
// of winter the canal is frozen.
const HARD_FROST = {
  morning:
    'Hard frost lies white on the towpath, and the canal is frozen from lock to lock.',
  afternoon:
    'The sun is out but gives no warmth, and the canal stays frozen hard.',
  evening:
    'The cold comes down hard with the dark, and the frozen canal creaks under it.',
  night:
    'It is a bitter, clear night, and the canal lies frozen under the stars.',
};
const SNOW = {
  morning:
    'Snow is falling on the frozen canal, and the towpath has gone soft and white.',
  afternoon:
    'Snow has fallen all day, and it lies deep on the frozen canal and the lock gates.',
  evening:
    'The snow has stopped, and the town lies quiet and white above the frozen canal.',
  night:
    'Snow lies thick over the town tonight, and the frozen canal is still.',
};
const ICE_WIND = {
  morning:
    'A raw wind blows down off the Upper Water, and the canal is frozen grey from bank to bank.',
  afternoon:
    'The sky stays low and grey, and the wind over the frozen canal cuts through any coat.',
  evening:
    'The wind drops at dusk, and the frost closes in again over the frozen canal.',
  night: 'A hard frost holds the town tonight, and the canal is frozen solid.',
};
const SLEET = {
  morning: 'Sleet is blowing up the locks, and the towpath is slush and mud.',
  afternoon: 'The sleet has turned to a cold, steady rain.',
  evening: 'The rain has stopped, and a raw cold settles in with the dark.',
  night: 'It is a raw, wet night, and water drips from every roof.',
};
const FROST = {
  morning:
    'There is frost on the towpath this morning, and thin ice at the edges of the canal.',
  afternoon:
    'The frost has gone from the towpath, and the afternoon is bright and cold.',
  evening: 'The sky is clear, and the cold is coming down fast.',
  night: 'It is a clear, frosty night, and the stars are sharp over the locks.',
};
const MIST = {
  morning:
    'The morning is grey and raw, and smoke hangs low over the chimneys.',
  afternoon: 'It stays grey and damp all day, and the lamps are lit early.',
  evening: 'A cold mist comes up off the water as the light goes.',
  night: 'The night is cold and black, with a thin rain falling.',
};
const SHOWERS = {
  morning:
    'Showers blow through with sun between them, and the towpath shines wet.',
  afternoon:
    'Another shower comes up the locks, and the sun is out again behind it.',
  evening: 'The showers have passed, and the evening smells of wet earth.',
  night: 'Rain patters on the roofs on and off through the night.',
};
const WIND = {
  morning:
    'A strong wind is blowing up the locks, and the water in them is choppy.',
  afternoon:
    'The wind is still blowing hard, tugging at shutters and washing lines.',
  evening: 'The wind is easing with the evening, though the clouds still race.',
  night: 'The wind is up tonight, rattling the shutters.',
};
const FOG = {
  morning:
    'Fog lies on the canal this morning, and the far side of the lock is lost in it.',
  afternoon: 'The morning fog has lifted, and the afternoon is mild and grey.',
  evening: 'The evening is still and mild after the morning fog.',
  night: 'The night is still and damp, with mist rising off the water.',
};
const HEAT = {
  morning: 'The morning is already warm, and the canal lies flat and still.',
  afternoon:
    'It is hot, the water in the locks hardly stirs, and the horses on the towpath walk slowly.',
  evening:
    'The heat is going out of the day, and the canal is as still as glass.',
  night: 'The night is warm, and windows stand open all along the locks.',
};
const HAZE = {
  morning: 'A haze lies over the still water, and the day is going to be hot.',
  afternoon:
    'The heat is heavy and close, and nothing moves on the water but the midges.',
  evening: 'The evening is close and still, and the canal smells of warm weed.',
  night: 'It is a close, still night, too warm for blankets.',
};
const THUNDER = {
  morning: 'The morning is hot and heavy, with clouds building over the hill.',
  afternoon:
    'Thunder rolls over the hill, and big warm drops fall on the still water.',
  evening: 'The storm has passed, and the air is cool and washed clean.',
  night: 'The night is cool after the storm, and the gutters still drip.',
};
const RAIN = {
  morning:
    'Rain is coming down steadily, and wet leaves lie thick on the towpath.',
  afternoon: 'It has rained all day, and the canal is running high and brown.',
  evening: 'The rain keeps on into the evening, drumming on the roofs.',
  night: 'Rain falls hard in the dark, and the gutters are overflowing.',
};
const GALE = {
  morning:
    'A gale is blowing down off the Upper Water, stripping the leaves from the trees.',
  afternoon:
    'The wind is still hard, and the moored barges strain at their ropes.',
  evening:
    'The wind is dropping with the dark, and leaves lie heaped against the lock gates.',
  night: 'The wind howls round the chimneys tonight.',
};
// The weathers each season can bring: a hard frost and the canal frozen in
// the heart of winter, rain and wind in spring and autumn, heat and still
// water in summer.
const FROZEN = [HARD_FROST, SNOW, ICE_WIND];
const WINTER = [SLEET, FROST, MIST];
const SPRING = [SHOWERS, WIND, FOG];
const SUMMER = [HEAT, HAZE, THUNDER];
const AUTUMN = [RAIN, GALE, FOG];

export function tells() {
  const now = world.time.local();
  const weathers = seasonOf(now);

  return [weathers[pick(dateOf(now), weathers.length)][partOf(now.hour)]];
}

// The weathers of the season a reading of the world's clock falls in.
function seasonOf(now) {
  if (frozen(now)) {
    return FROZEN;
  }
  if (now.month <= 2 || now.month === 12) {
    return WINTER;
  }
  if (now.month <= 5) {
    return SPRING;
  }
  return now.month <= 8 ? SUMMER : AUTUMN;
}

// Whether the canal is frozen: through the heart of winter, the world's
// January.
function frozen({month}) {
  return month === 1;
}

// The part of the day an hour is in.
function partOf(hour) {
  if (hour < 6 || hour >= 21) {
    return 'night';
  }
  if (hour < 12) {
    return 'morning';
  }
  return hour < 17 ? 'afternoon' : 'evening';
}

// A day of the world's calendar as text: 212-3-21.
function dateOf({year, month, day}) {
  return `${year}-${month}-${day}`;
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
