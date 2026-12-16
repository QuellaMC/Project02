import {useEffect, useRef} from 'react';

import type {CharacterSummary} from '@project02/wire/contract';
import {Face} from './faces.tsx';
import type {Session} from './session.ts';
import {Chevron, Icon, SolidTile, Switch} from './settings-controls.tsx';
import {StatePill} from './thread.tsx';

export function ChatInfo({
  character,
  conversationId,
  notifications,
  session,
  onClose,
}: {
  readonly character: CharacterSummary;
  readonly conversationId: string;
  readonly notifications: boolean;
  readonly session: Session;
  readonly onClose: () => void;
}) {
  const close = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    close.current?.focus();
  }, []);

  return (
    <aside
      className="chat-info"
      aria-label="Chat Info"
      onKeyDown={event => {
        if (event.key === 'Escape') {
          onClose();
        }
      }}
    >
      <div className="chat-info-head">
        <h2 className="chat-info-title">Chat Info</h2>
        <button
          type="button"
          className="ui-round chat-info-close"
          aria-label="Close"
          ref={close}
          onClick={onClose}
        >
          <Icon name="cross" size={14} weight={2.4} />
        </button>
      </div>
      <div className="chat-info-body">
        <div className="chat-info-hero">
          <Face id={character.id} name={character.displayName} size="info" />
          <h3 className="chat-info-name">{character.displayName}</h3>
          <StatePill character={character} />
        </div>
        <div className="ui-card">
          <div className="ui-row">
            <SolidTile icon="bellslash" tint="indigo" size={28} />
            <span className="ui-title chat-info-label">Mute</span>
            <Switch
              on={!notifications}
              label="Mute"
              onToggle={() => {
                void session.setNotifications(conversationId, !notifications);
              }}
            />
          </div>
        </div>
        <div className="ui-card">
          <button
            type="button"
            className="ui-row"
            onClick={() => {
              void session.openSettings({
                kind: 'character',
                characterId: character.id,
              });
            }}
          >
            <SolidTile icon="sliders" tint="gray" size={28} />
            <span className="ui-title chat-info-label">Settings</span>
            <Chevron />
          </button>
        </div>
      </div>
    </aside>
  );
}
