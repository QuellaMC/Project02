import type {GatewayEvent} from '@project02/wire/contract';
import type {DesktopNotification} from './window-calls.ts';

export function notificationFor(
  notified: ReadonlySet<string>,
  event: GatewayEvent,
  focused: boolean,
):
  | {
      readonly notification: DesktopNotification;
      readonly notified: ReadonlySet<string>;
    }
  | undefined {
  if (focused || event.kind !== 'chat_message' || !event.notify) {
    return undefined;
  }

  const {messageId, speakerName, text, translation} = event.message;

  return notified.has(messageId)
    ? undefined
    : {
        notification: {title: speakerName, body: translation ?? text},
        notified: new Set(notified).add(messageId),
      };
}
