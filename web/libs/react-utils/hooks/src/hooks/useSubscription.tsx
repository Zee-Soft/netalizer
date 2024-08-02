import React from 'react';
import { Subscribable, Subscription, SubscribableEvent } from '@zsoft/subscribable';
import { runningServerSide } from '@zsoft/helper-functions';

export const UseSubscriberContext = React.createContext(true);

export const useSubscriber = <
  T extends Subscribable<E>,
  E extends SubscribableEvent<string> = T extends Subscribable<infer E1> ? E1 : never,
>(
  subscribable: T | undefined,
  callback: (event: E) => void,
  types?: E['type'][],
  disableTimeout = false,
  ...args: readonly unknown[]
): [Subscription<T, E> | undefined, T | undefined] => {
  const state = React.useRef<{
    previousCallback: (event: E) => void;
    previousSubscribable: T | undefined;
    subscribable: T | undefined;
    subscription: Subscription<T, E> | undefined;
  }>({
    previousCallback: callback,
    previousSubscribable: subscribable,
    subscribable: subscribable,
    subscription: undefined,
  });
  const buffer = React.useRef<E[]>([]);
  const activeSubscription = React.useRef(false);
  const onEvent = React.useCallback(
    (event: E, noTimeout?: boolean) => {
      if (activeSubscription.current) {
        if (disableTimeout || noTimeout) {
          callback(event);
        } else {
          setTimeout(() => callback(event), 0);
        }
      } else {
        buffer.current.push(event);
      }
    },
    [callback, disableTimeout],
  );

  const isActive = React.useContext(UseSubscriberContext);

  React.useEffect(() => {
    if (isActive) {
      activeSubscription.current = true;
      buffer.current.forEach(e => onEvent(e, true));
      buffer.current = [];
    } else {
      activeSubscription.current = false;
    }
  }, [onEvent, isActive]);

  React.useEffect(() => {
    return () => {
      const {
        current: { subscription },
      } = state;
      return subscription?.unsubscribe();
    };
  }, []);

  if (runningServerSide()) {
    return [undefined, undefined];
  }

  if (subscribable !== state.current.previousSubscribable) {
    state.current.subscription?.unsubscribe();
    state.current.subscription = undefined;
    state.current.subscribable = subscribable;
    state.current.previousSubscribable = subscribable;
  }

  if (state.current.subscription) {
    if (callback !== state.current.previousCallback) {
      state.current.subscription.update(onEvent);
    }
  } else {
    state.current.subscription = state.current.subscribable?.subscribe(onEvent, types, ...args) as
      | Subscription<T, E>
      | undefined;
  }
  state.current.previousCallback = callback;

  return [state.current.subscription, state.current.subscribable];
};
