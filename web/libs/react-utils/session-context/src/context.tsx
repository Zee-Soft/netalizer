import React from 'react';
import { createSession, getGlobalManager, Session } from '@zsoft/session';

interface SessionProps {
  session?: Session | undefined;
}

export const SessionContext = React.createContext<Session>(getGlobalManager());

export type SessionContextType = React.ContextType<typeof SessionContext>;

export const SessionContextProvider: React.FC<React.PropsWithChildren<SessionProps>> = React.memo(props => {
  const value = React.useMemo<Session>(() => props.session ?? createSession(), [props.session]);

  return <SessionContext.Provider value={value}>{props.children}</SessionContext.Provider>;
});

export const useSession = (): Session => {
  return React.useContext(SessionContext);
}
