package main

import (
	"errors"
	"fmt"
	"log"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"sort"
	"strconv"
	"strings"
)

type config struct {
	Name         string
	Kind         string
	Path         string
	Dependencies []string
	Test         dependency
	Commands     commandConfig
	Compose      composeConfig
}

type commandConfig struct {
	Build  string
	Deploy string
}

type composeConfig struct {
	Prod  string
	Local string
	CiCd  string
}

type dependency struct {
	Location string
	Services []string
}

func main() {
	if len(os.Args) < 2 {
		log.Fatalf("usage: %s <action> <service> <env> [arg]", os.Args[0])
	}

	action := os.Args[1]
	if action == "list" {
		if err := printAvailableTargets(); err != nil {
			log.Fatal(err)
		}
		return
	}

	if len(os.Args) < 4 {
		log.Fatalf("usage: %s <action> <service> <env> [arg]", os.Args[0])
	}

	service := os.Args[2]
	env := os.Args[3]
	extraArg := ""
	if len(os.Args) > 4 {
		extraArg = strings.Join(os.Args[4:], " ")
	}

	if err := validateAction(action); err != nil {
		log.Fatal(err)
	}
	if err := validateEnv(env); err != nil {
		log.Fatal(err)
	}

	serviceFile, err := resolveServiceFile(service)
	if err != nil {
		log.Fatal(err)
	}

	cfg, err := readConfig(serviceFile)
	if err != nil {
		log.Fatal(err)
	}

	if action == "deploy" && strings.TrimSpace(cfg.Commands.Deploy) != "" {
		if err := runDeployWithDependencies(serviceFile, env, cfg, isMonitoringEnabled(os.Getenv("MONITORING"))); err != nil {
			log.Fatal(err)
		}
		return
	}

	if handled, err := runManifestCommand(action, cfg); handled {
		if err != nil {
			log.Fatal(err)
		}
		return
	}

	composeFiles, err := resolveComposeFiles(serviceFile, env, false, isMonitoringEnabled(os.Getenv("MONITORING")))
	if err != nil {
		log.Fatal(err)
	}

	commandArgs, err := dockerComposeArgs(action, composeFiles, extraArg)
	if err != nil {
		log.Fatal(err)
	}

	if action == "print" {
		fmt.Printf("docker compose %s\n", strings.Join(commandArgs, " "))
		return
	}

	runCommand("docker", append([]string{"compose"}, commandArgs...)...)
}

func validateAction(action string) error {
	valid := map[string]struct{}{
		"up":          {},
		"up-no-watch": {},
		"down":        {},
		"erase":       {},
		"build":       {},
		"deploy":      {},
		"logs":        {},
		"log":         {},
		"config":      {},
		"print":       {},
		"list":        {},
	}
	if _, ok := valid[action]; !ok {
		return fmt.Errorf("invalid action %q", action)
	}
	return nil
}

func validateEnv(env string) error {
	valid := map[string]struct{}{
		"local": {},
		"prod":  {},
		"ci-cd": {},
	}
	if _, ok := valid[env]; !ok {
		return fmt.Errorf("invalid env %q", env)
	}
	return nil
}

func resolveServiceFile(service string) (string, error) {
	service = normalizeTarget(service)
	if fileExists(service) {
		return service, nil
	}

	manifests, err := discoverServiceConfigs()
	if err != nil {
		return "", err
	}

	for _, cfg := range manifests {
		for _, alias := range manifestAliases(cfg) {
			if normalizeTarget(alias) == service {
				return cfg.Path, nil
			}
		}
	}

	available := availableTargets(manifests)
	return "", fmt.Errorf("unsupported compose target %q\navailable targets: %s", service, strings.Join(available, ", "))
}

func resolveComposeFiles(serviceFile, env string, includeTest, includeMonitoring bool) ([]string, error) {
	visited := map[string]bool{}
	files := []string{}
	if err := collectComposeFiles(serviceFile, env, includeTest, visited, &files); err != nil {
		return nil, err
	}

	if err := appendMonitoringComposeFiles(serviceFile, env, visited, &files, includeMonitoring); err != nil {
		return nil, err
	}

	return files, nil
}

func resolveDependencyComposeFiles(serviceFile, env string, includeMonitoring bool) ([]string, error) {
	cfg, err := readConfig(serviceFile)
	if err != nil {
		return nil, err
	}

	visited := map[string]bool{}
	files := []string{}
	for _, dep := range cfg.Dependencies {
		if err := collectComposeFiles(dep, env, false, visited, &files); err != nil {
			return nil, err
		}
	}

	if err := appendMonitoringComposeFiles(serviceFile, env, visited, &files, includeMonitoring); err != nil {
		return nil, err
	}

	return files, nil
}

func appendMonitoringComposeFiles(serviceFile, env string, visited map[string]bool, files *[]string, includeMonitoring bool) error {
	if !includeMonitoring {
		return nil
	}

	monitoringFile, err := resolveServiceFile("monitoring")
	if err != nil {
		return err
	}

	if includeMonitoring && serviceFile != monitoringFile {
		if err := collectComposeFiles(monitoringFile, env, false, visited, files); err != nil {
			return err
		}
	}

	return nil
}

func collectComposeFiles(serviceFile, env string, includeTest bool, visited map[string]bool, files *[]string) error {
	if visited[serviceFile] {
		return nil
	}
	visited[serviceFile] = true

	cfg, err := readConfig(serviceFile)
	if err != nil {
		return err
	}

	for _, dep := range cfg.Dependencies {
		if err := collectComposeFiles(dep, env, includeTest, visited, files); err != nil {
			return err
		}
	}

	composeFile, err := selectComposeFile(cfg, env)
	if err != nil {
		return fmt.Errorf("%s: %w", serviceFile, err)
	}
	appendUnique(files, composeFile)

	if includeTest && cfg.Test.Location != "" {
		appendUnique(files, cfg.Test.Location)
	}

	return nil
}

func selectComposeFile(cfg config, env string) (string, error) {
	switch env {
	case "prod":
		if cfg.Compose.Prod == "" {
			return "", errors.New("prod compose file is not configured")
		}
		return cfg.Compose.Prod, nil
	case "local":
		if cfg.Compose.Local == "" {
			return "", errors.New("local compose file is not configured")
		}
		return cfg.Compose.Local, nil
	case "ci-cd":
		if cfg.Compose.CiCd != "" {
			return cfg.Compose.CiCd, nil
		}
		if cfg.Compose.Local == "" {
			return "", errors.New("ci-cd and local compose files are not configured")
		}
		return cfg.Compose.Local, nil
	default:
		return "", fmt.Errorf("unsupported env %q", env)
	}
}

func dockerComposeArgs(action string, composeFiles []string, extraArg string) ([]string, error) {
	args := []string{}
	if _, err := os.Stat(".env"); err == nil {
		args = append(args, "--env-file", "./.env")
	}

	projectPrefix := os.Getenv("PROJECT_PREFIX")
	if projectPrefix == "" {
		projectPrefix = "netalizer"
	}

	args = append(args, "-p", projectPrefix, "--project-directory", ".")
	for _, file := range composeFiles {
		args = append(args, "-f", file)
	}

	switch action {
	case "up":
		args = append(args, "up", "--watch")
	case "up-no-watch":
		args = append(args, "up")
	case "down":
		args = append(args, "down")
	case "erase":
		args = append(args, "down", "-v")
	case "build":
		args = append(args, "build", "--progress=plain")
	case "deploy":
		args = append(args, "up")
	case "logs":
		args = append(args, "logs", "-f")
	case "log":
		if strings.TrimSpace(extraArg) == "" {
			return nil, errors.New("log action requires a service name")
		}
		args = append(args, "logs", "-f", extraArg)
	case "config":
		args = append(args, "config")
	case "print":
	}

	return args, nil
}

func dockerComposeDetachedUpArgs(composeFiles []string) []string {
	args := []string{}
	if _, err := os.Stat(".env"); err == nil {
		args = append(args, "--env-file", "./.env")
	}

	projectPrefix := os.Getenv("PROJECT_PREFIX")
	if projectPrefix == "" {
		projectPrefix = "netalizer"
	}

	args = append(args, "-p", projectPrefix, "--project-directory", ".")
	for _, file := range composeFiles {
		args = append(args, "-f", file)
	}

	args = append(args, "up", "-d")
	return args
}

func readConfig(path string) (config, error) {
	data, err := os.ReadFile(filepath.Clean(convertToOSPath(path)))
	if err != nil {
		return config{}, fmt.Errorf("read %s: %w", path, err)
	}

	cfg := config{Path: path}
	section := ""
	testSection := ""

	for _, line := range strings.Split(string(data), "\n") {
		line = stripComment(line)
		trimmed := strings.TrimSpace(line)
		if trimmed == "" {
			continue
		}

		indent := leadingSpaces(line)
		if indent == 0 {
			section = ""
			testSection = ""
		}

		switch {
		case indent == 0 && strings.HasPrefix(trimmed, "name:"):
			cfg.Name = parseScalar(trimmed[len("name:"):])
		case indent == 0 && strings.HasPrefix(trimmed, "kind:"):
			cfg.Kind = parseScalar(trimmed[len("kind:"):])
		case indent == 0 && trimmed == "dependencies:":
			section = "dependencies"
		case indent == 0 && trimmed == "commands:":
			section = "commands"
		case indent == 0 && trimmed == "compose:":
			section = "compose"
		case indent == 0 && trimmed == "test:":
			section = "test"
		case section == "commands" && strings.HasPrefix(trimmed, "build:"):
			cfg.Commands.Build = parseScalar(trimmed[len("build:"):])
		case section == "commands" && strings.HasPrefix(trimmed, "deploy:"):
			cfg.Commands.Deploy = parseScalar(trimmed[len("deploy:"):])
		case section == "compose" && strings.HasPrefix(trimmed, "prod:"):
			cfg.Compose.Prod = parseScalar(trimmed[len("prod:"):])
		case section == "compose" && strings.HasPrefix(trimmed, "local:"):
			cfg.Compose.Local = parseScalar(trimmed[len("local:"):])
		case section == "compose" && strings.HasPrefix(trimmed, "ci-cd:"):
			cfg.Compose.CiCd = parseScalar(trimmed[len("ci-cd:"):])
		case section == "dependencies" && strings.HasPrefix(trimmed, "- "):
			cfg.Dependencies = append(cfg.Dependencies, parseScalar(trimmed[2:]))
		case section == "test" && strings.HasPrefix(trimmed, "location:"):
			cfg.Test.Location = parseScalar(trimmed[len("location:"):])
		case section == "test" && strings.HasPrefix(trimmed, "service:"):
			testSection = "service"
		case section == "test" && testSection == "service" && strings.HasPrefix(trimmed, "- "):
			cfg.Test.Services = append(cfg.Test.Services, parseScalar(trimmed[2:]))
		}
	}

	return cfg, nil
}

func runManifestCommand(action string, cfg config) (bool, error) {
	var command string
	switch action {
	case "build":
		command = cfg.Commands.Build
	default:
		return false, nil
	}

	if strings.TrimSpace(command) == "" {
		return false, nil
	}

	runShellCommand(command)
	return true, nil
}

func runDeployWithDependencies(serviceFile, env string, cfg config, includeMonitoring bool) error {
	composeFiles, err := resolveDependencyComposeFiles(serviceFile, env, includeMonitoring)
	if err != nil {
		return err
	}

	if len(composeFiles) > 0 {
		commandArgs := dockerComposeDetachedUpArgs(composeFiles)
		runCommand("docker", append([]string{"compose"}, commandArgs...)...)
	}

	runShellCommand(cfg.Commands.Deploy)
	return nil
}

func discoverServiceConfigs() ([]config, error) {
	roots := []string{"./services", "./apps/web", "./infra"}
	configs := []config{}
	seen := map[string]bool{}

	for _, root := range roots {
		rootPath := filepath.Clean(convertToOSPath(root))
		if !fileExists(root) {
			continue
		}

		err := filepath.WalkDir(rootPath, func(path string, entry os.DirEntry, walkErr error) error {
			if walkErr != nil {
				return walkErr
			}
			if entry.IsDir() {
				return nil
			}
			if entry.Name() != "service.yml" {
				return nil
			}

			workspacePath := filepath.ToSlash(path)
			if !strings.HasPrefix(workspacePath, ".") {
				workspacePath = "./" + strings.TrimPrefix(workspacePath, "./")
			}
			if seen[workspacePath] {
				return nil
			}

			cfg, err := readConfig(workspacePath)
			if err != nil {
				return err
			}
			seen[workspacePath] = true
			configs = append(configs, cfg)
			return nil
		})
		if err != nil {
			return nil, err
		}
	}

	sort.Slice(configs, func(i, j int) bool {
		return configs[i].Path < configs[j].Path
	})

	return configs, nil
}

func manifestAliases(cfg config) []string {
	aliases := []string{cfg.Path}
	if cfg.Name != "" {
		aliases = append(aliases, cfg.Name)
	}

	trimmed := strings.TrimPrefix(cfg.Path, "./")
	trimmed = strings.TrimSuffix(trimmed, "/service.yml")
	aliases = append(aliases, trimmed)
	aliases = append(aliases, filepath.Base(trimmed))

	switch {
	case strings.HasPrefix(trimmed, "services/"):
		aliases = append(aliases, strings.TrimPrefix(trimmed, "services/"))
	case strings.HasPrefix(trimmed, "apps/web/"):
		aliases = append(aliases, strings.TrimPrefix(trimmed, "apps/web/"))
	case trimmed == "infra":
		aliases = append(aliases, "base", "infra")
	case strings.HasPrefix(trimmed, "infra/docker-compose/"):
		aliases = append(aliases, strings.TrimPrefix(trimmed, "infra/docker-compose/"))
	}

	return uniqueStrings(aliases)
}

func availableTargets(configs []config) []string {
	targets := []string{}
	for _, cfg := range configs {
		if cfg.Name != "" {
			targets = append(targets, cfg.Name)
		}
		trimmed := strings.TrimSuffix(strings.TrimPrefix(cfg.Path, "./"), "/service.yml")
		targets = append(targets, trimmed)
	}
	result := uniqueStrings(targets)
	sort.Strings(result)
	return result
}

func printAvailableTargets() error {
	configs, err := discoverServiceConfigs()
	if err != nil {
		return err
	}

	for _, cfg := range configs {
		name := cfg.Name
		if name == "" {
			name = filepath.Base(strings.TrimSuffix(cfg.Path, "/service.yml"))
		}
		fmt.Printf("%-20s %-12s %s\n", name, cfg.Kind, cfg.Path)
	}

	return nil
}

func fileExists(path string) bool {
	_, err := os.Stat(filepath.Clean(convertToOSPath(path)))
	return err == nil
}

func normalizeTarget(value string) string {
	value = filepath.ToSlash(strings.TrimSpace(value))
	value = strings.TrimPrefix(value, "./")
	if value == "" {
		return value
	}
	return "./" + value
}

func stripComment(line string) string {
	if idx := strings.Index(line, "#"); idx >= 0 {
		return line[:idx]
	}
	return line
}

func leadingSpaces(line string) int {
	count := 0
	for _, r := range line {
		if r != ' ' {
			break
		}
		count++
	}
	return count
}

func parseScalar(value string) string {
	value = strings.TrimSpace(value)
	return strings.Trim(value, "\"'")
}

func appendUnique(values *[]string, value string) {
	for _, existing := range *values {
		if existing == value {
			return
		}
	}
	*values = append(*values, value)
}

func uniqueStrings(values []string) []string {
	seen := map[string]bool{}
	result := make([]string, 0, len(values))
	for _, value := range values {
		value = strings.TrimSpace(value)
		if value == "" || seen[value] {
			continue
		}
		seen[value] = true
		result = append(result, value)
	}
	return result
}

func isMonitoringEnabled(value string) bool {
	if value == "" {
		return false
	}

	enabled, err := strconv.ParseBool(value)
	if err == nil {
		return enabled
	}

	switch strings.ToLower(value) {
	case "on", "yes", "y":
		return true
	default:
		return false
	}
}

func runCommand(name string, args ...string) {
	log.Printf("running: %s %s", name, strings.Join(args, " "))

	cmd := exec.Command(name, args...)
	cmd.Stdout = os.Stdout
	cmd.Stderr = os.Stderr
	cmd.Stdin = os.Stdin

	if err := cmd.Run(); err != nil {
		log.Fatal(err)
	}
}

func runShellCommand(command string) {
	log.Printf("running shell command: %s", command)

	var cmd *exec.Cmd
	if runtime.GOOS == "windows" {
		cmd = exec.Command("cmd", "/C", command)
	} else {
		cmd = exec.Command("sh", "-c", command)
	}

	cmd.Stdout = os.Stdout
	cmd.Stderr = os.Stderr
	cmd.Stdin = os.Stdin

	if err := cmd.Run(); err != nil {
		log.Fatal(err)
	}
}

func convertToOSPath(path string) string {
	if runtime.GOOS == "windows" {
		return filepath.FromSlash(path)
	}
	return path
}
