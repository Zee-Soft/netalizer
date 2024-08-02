import { Session } from "@zsoft/session";
import { Subscribable, SubscribableEventType, SubscribableReconnectingSocket, Subscription } from "@zsoft/subscribable";
import { Environment } from "./environment";


interface RawDataSocketEvent {
  msg: string;
  type: "response";
}

export class RawDataManager extends Subscribable<RawDataSocketEvent> {
  private socket;
  private socketSubscription?: Subscription<SubscribableReconnectingSocket>;

  constructor(session: Session) {
    super();
    this.socket = new SubscribableReconnectingSocket(session.getEnvironment(Environment).url)
  }

  public static getName = () => Environment.getName();

  protected override onFirstSubscription = () => {
    if (this.socketSubscription === undefined) {
      this.socketSubscription = this.socket.subscribe(this.onMessage);
    }
    this.socket.open();
  }

  protected override onZeroSubscriptions = () => {
    this.socketSubscription?.unsubscribe();
    this.socketSubscription = undefined;
    this.socket.close();
  }

  private onMessage = (event: SubscribableEventType<SubscribableReconnectingSocket>) => {
    switch (event.type) {
      case "response":
        this.dispatch(event as RawDataSocketEvent);
        break;
    }
  }
}
