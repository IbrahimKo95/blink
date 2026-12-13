import notifier from 'node-notifier';

export interface CodeNotification {
  code: string;
  from: string;
  account: string;
  copied: boolean;
}

export type Notify = (notification: CodeNotification) => void;

/** Notification système : SnoreToast sur Windows, notify-send (libnotify) sur Linux. */
export const notify: Notify = ({ code, from, account, copied }) => {
  notifier.notify({
    title: copied ? `Code ${code} copié` : `Code ${code}`,
    message: `De : ${from}\nPour : ${account}`,
    sound: false,
    wait: false,
  });
};
