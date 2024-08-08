export class Environment {
  public static getName = () => 'zsoft-raw-data';
  public static getEnvironment = (env: Record<string, string>) => ({
    url: new URL(env['url'] ?? 'ws://172.22.195.57:9000'),
  });
}
