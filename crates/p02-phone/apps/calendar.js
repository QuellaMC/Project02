// The Calendar: the month it is, today, and what she keeps on a day, all in
// her calendar.
//
// It keeps, in phone.storage: `events`, each with what it is, its `title`,
// the day of her calendar it is on (`year`, `month` and `day`) and, when it
// has one, its `time`, an hour and a minute; and `issued`, how many ids it
// has given, so that none is given twice. An event with a time still to come
// has one ring, under its own id, at that time. What lies before today is
// let go the next time she adds or removes an event.

export const manifest = {
  format: 'project02.app.v1',
  id: 'calendar',
  name: 'Calendar',
  summary: 'The month, and what is on each day',
  version: '1.0.0',
  icon: 'calendar',
  tint: 'red',
  wakes: true,
  views: [{id: 'calendar', title: 'Calendar', icon: 'calendar'}],
  opensOn: 'calendar',
  actions: [
    {
      name: 'add_event',
      description:
        'Add an event to a day, with a time when it has one: it rings then.',
      did: 'Added an event',
      view: 'calendar',
      input: {
        type: 'object',
        properties: {
          title: {
            type: 'string',
            minLength: 1,
            maxLength: 64,
            description: 'What it is, in one line.',
          },
          month: {type: 'integer', minimum: 1, maximum: 12},
          day: {type: 'integer', minimum: 1, maximum: 31},
          year: {
            type: 'integer',
            description: 'Without it, the next such day.',
          },
          time: {
            type: 'object',
            description: 'Its time of day, when it has one.',
            properties: {
              hour: {
                type: 'integer',
                minimum: 0,
                maximum: 23,
                description: 'On a 24-hour clock.',
              },
              minute: {type: 'integer', minimum: 0, maximum: 59},
            },
            required: ['hour', 'minute'],
            additionalProperties: false,
          },
        },
        required: ['title', 'month', 'day'],
        additionalProperties: false,
      },
    },
    {
      name: 'remove_event',
      description: 'Remove an event.',
      did: 'Removed an event',
      view: 'calendar',
      input: {
        type: 'object',
        properties: {
          id: {
            type: 'string',
            description: "The event's id, as the Calendar shows it.",
          },
        },
        required: ['id'],
        additionalProperties: false,
      },
    },
  ],
};

const WEEKDAYS = [
  'Monday',
  'Tuesday',
  'Wednesday',
  'Thursday',
  'Friday',
  'Saturday',
  'Sunday',
];
const MONTHS = [
  'January',
  'February',
  'March',
  'April',
  'May',
  'June',
  'July',
  'August',
  'September',
  'October',
  'November',
  'December',
];
// The days each month has at most: February has its 29th in a leap year
// alone.
const LENGTHS = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
// The most events it keeps.
const EVENTS = 64;
// The most events Coming Up shows.
const COMING_UP = 8;

export function screen() {
  const today = phone.time.local();
  const events = items()
    .filter(event => !before(event, today))
    .toSorted(soonestFirst);
  const todays = events.filter(event => sameDay(event, today));
  const coming = events.filter(event => !sameDay(event, today));

  return {
    items: [
      monthOf(today, events),
      group(
        'Today',
        todays.map(event => ({
          id: event.id,
          title: event.title,
          value: event.time === undefined ? undefined : clockTime(event.time),
        })),
      ),
      group(
        'Coming Up',
        coming.slice(0, COMING_UP).map(event => ({
          id: event.id,
          title: event.title,
          value: shortDay(event),
        })),
      ),
    ],
  };
}

export function add_event({title, month, day, year, time}) {
  const today = phone.time.local();
  const events = lettingGo(today);

  if (events.length >= EVENTS) {
    throw new Error(
      `The calendar holds ${EVENTS} events at most: remove one to add another.`,
    );
  }

  const event = {
    id: issue(),
    title: titled(title),
    year: yearOf({year, month, day}, today),
    month,
    day,
    time,
  };

  phone.storage.set('events', [...events, event]);
  if (time !== undefined) {
    const at = phone.time.at({year: event.year, month, day, ...time});

    if (at > phone.time.now()) {
      phone.rings.set({id: event.id, at, title: 'Event', body: title});
    }
  }
  return about(event, today);
}

export function remove_event({id}) {
  const today = phone.time.local();
  const event = found(id);

  phone.storage.set(
    'events',
    lettingGo(today).filter(kept => kept.id !== id),
  );
  phone.rings.cancel(id);
  return {...about(event, today), removed: true};
}

// The month today is in, today marked and a dot on each of its days that
// holds something from today on; its year is told when her calendar counts
// years.
function monthOf(today, events) {
  const {year, month} = today;
  const marked = events
    .filter(event => event.year === year && event.month === month)
    .map(event => event.day);

  return {
    kind: 'month',
    name: MONTHS[month - 1],
    year: today.countsYears ? String(year) : undefined,
    begins: weekdayOf({year, month, day: 1}),
    days: daysIn(year, month),
    today: today.day,
    marked: [...new Set(marked)],
  };
}

// Rows under `header`, or with none its header over No Events, as the Clock
// draws a list with nothing in it.
function group(header, rows) {
  return rows.length > 0
    ? {kind: 'list', header, rows}
    : {kind: 'text', header, text: 'No Events'};
}

// The events it keeps from today on, the rings of those before today
// cancelled: what lies before today is let go as she adds or removes one.
function lettingGo(today) {
  const events = items();

  for (const event of events.filter(kept => before(kept, today))) {
    phone.rings.cancel(event.id);
  }
  return events.filter(kept => !before(kept, today));
}

// The year of the day she gives: the year she gives with it, or else the
// first from today's in which the month has that day and the day is not
// before today. A day the month does not have, or one before today, is
// refused.
function yearOf({year, month, day}, today) {
  const date = `${MONTHS[month - 1]} ${day}`;

  if (year === undefined) {
    if (day > LENGTHS[month - 1]) {
      throw new Error(`There is no ${date}.`);
    }

    let next = today.year;

    while (
      day > daysIn(next, month) ||
      before({year: next, month, day}, today)
    ) {
      next += 1;
    }
    return next;
  }
  if (day > daysIn(year, month)) {
    throw new Error(`There is no ${date}, ${year}.`);
  }
  if (before({year, month, day}, today)) {
    throw new Error(`${date}, ${year} has passed.`);
  }
  return year;
}

// `title`, once an event can have it: one line that is not blank.
function titled(title) {
  if (title.trim() === '' || /[\n\r]/.test(title)) {
    throw new Error('An event is one line that says what it is.');
  }
  return title;
}

// An event as an answer says it: its id, what it is, its day, with its year
// when her calendar counts years, and its time when it has one.
function about(event, today) {
  const weekday = WEEKDAYS[weekdayOf(event) - 1];
  const day = `${weekday}, ${MONTHS[event.month - 1]} ${event.day}`;

  return {
    id: event.id,
    title: event.title,
    day: today.countsYears ? `${day}, ${event.year}` : day,
    time: event.time === undefined ? undefined : clockTime(event.time),
  };
}

// An event's day as a row shows it: Thu, Apr 9.
function shortDay(event) {
  const weekday = WEEKDAYS[weekdayOf(event) - 1].slice(0, 3);

  return `${weekday}, ${MONTHS[event.month - 1].slice(0, 3)} ${event.day}`;
}

// The day of the week a day of her calendar falls on, 1 (Monday) to 7
// (Sunday), as her phone reads it at midday that day.
function weekdayOf({year, month, day}) {
  const midday = phone.time.at({year, month, day, hour: 12, minute: 0});

  return phone.time.local(midday).weekday;
}

// How many days `month` has in `year`.
function daysIn(year, month) {
  return month === 2 && !leap(year) ? 28 : LENGTHS[month - 1];
}

function leap(year) {
  return year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
}

function before(one, other) {
  return dayOrder(one) < dayOrder(other);
}

function sameDay(one, other) {
  return dayOrder(one) === dayOrder(other);
}

// Soonest first: by day, and in a day what takes the day before what has a
// time, then by time.
function soonestFirst(one, other) {
  return dayOrder(one) - dayOrder(other) || minuteOf(one) - minuteOf(other);
}

// A day of her calendar as one number that orders days: 2120409 for April 9,
// 212.
function dayOrder({year, month, day}) {
  return (year * 100 + month) * 100 + day;
}

// The minute of its day an event is at, and -1 for one that takes the day.
function minuteOf({time}) {
  return time === undefined ? -1 : time.hour * 60 + time.minute;
}

// The events it keeps, none before it keeps any.
function items() {
  return phone.storage.get('events') ?? [];
}

// The event with `id`, or a refusal saying there is none.
function found(id) {
  const event = items().find(kept => kept.id === id);

  if (event === undefined) {
    throw new Error(`There is no event with the id "${id}".`);
  }
  return event;
}

// A new id: e1, then e2.
function issue() {
  const issued = (phone.storage.get('issued') ?? 0) + 1;

  phone.storage.set('issued', issued);
  return `e${issued}`;
}

// A time of day as a clock shows it: 7:00 AM.
function clockTime({hour, minute}) {
  return `${hour % 12 || 12}:${pad(minute)} ${hour < 12 ? 'AM' : 'PM'}`;
}

function pad(number) {
  return String(number).padStart(2, '0');
}
