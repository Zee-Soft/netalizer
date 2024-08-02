import { SessionContextProvider } from '@zsoft/session-context';
import { Dashboard } from './dashboard';

export function App() {
  return (
    <SessionContextProvider>
      <Dashboard />
    </SessionContextProvider>
  );
}

export default App;
