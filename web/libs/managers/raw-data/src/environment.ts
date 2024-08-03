export class Environment {
  public static getName = () => 'zsoft-raw-data';
  public static getEnvironment = (env: Record<string, string>) => ({
    url: new URL(env['url'] ?? 'ws://192.168.1.45:9000'),
  });
}
