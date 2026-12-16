import {createContext, useContext} from 'react';

import {avatarColor, initialOf} from './look.ts';

/**
 * How a face finds her picture by her id, in the part of the page it is
 * drawn in: among the portraits its surface keeps, or in a file before she
 * is added. None, and her face is her initial.
 */
export const Pictures = createContext<
  (characterId: string) => string | undefined
>(() => undefined);

/** Her name is always beside it, so a reader of the screen passes over it. */
export function Face({
  id,
  name,
  size,
}: {
  readonly id: string;
  readonly name: string;
  readonly size:
    | 'crowd'
    | 'bar'
    | 'side'
    | 'line'
    | 'row'
    | 'chat'
    | 'list'
    | 'page'
    | 'welcome'
    | 'info'
    | 'preview';
}) {
  const picture = useContext(Pictures)(id);

  return picture === undefined ? (
    <span
      className={`face face-${size}`}
      style={{background: avatarColor(id)}}
      aria-hidden="true"
    >
      {initialOf(name)}
    </span>
  ) : (
    <img
      className={`face face-${size}`}
      src={picture}
      alt=""
      draggable={false}
    />
  );
}

export function PersonFace({
  name,
  size,
}: {
  readonly name: string;
  readonly size: 'you' | 'row' | 'chat' | 'page';
}) {
  return (
    <span className={`face face-${size} face-person`} aria-hidden="true">
      {initialOf(name)}
    </span>
  );
}
