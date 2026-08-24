/// Typed models for the LazyPod remote monitoring API (v1 contract).
///
/// Parsing is deliberately tolerant: optional fields degrade to safe
/// defaults instead of throwing, so a slightly chatty server cannot crash
/// the client scaffold.
library;

/// Response of GET /healthz.
class HealthInfo {
  const HealthInfo({required this.status});

  factory HealthInfo.fromJson(Map<String, dynamic> json) {
    return HealthInfo(status: (json['status'] ?? '').toString());
  }

  final String status;
}

/// Response of GET /version.
class ServerVersion {
  const ServerVersion({
    required this.name,
    required this.version,
    required this.apiVersion,
    required this.capabilities,
  });

  factory ServerVersion.fromJson(Map<String, dynamic> json) {
    final rawCapabilities = json['capabilities'];
    return ServerVersion(
      name: (json['name'] ?? 'lazypod').toString(),
      version: (json['version'] ?? '').toString(),
      apiVersion: (json['api_version'] ?? '').toString(),
      capabilities: rawCapabilities is List
          ? rawCapabilities.map((c) => c.toString()).toList(growable: false)
          : const <String>[],
    );
  }

  final String name;
  final String version;
  final String apiVersion;
  final List<String> capabilities;

  /// Whether the server advertises container lifecycle actions.
  bool get hasActions => capabilities.contains('actions');
}

/// A container entry as returned by /api/v1/snapshot and paged listings.
class ContainerInfo {
  const ContainerInfo({
    required this.id,
    required this.name,
    required this.image,
    required this.state,
    required this.status,
    required this.engine,
    this.ports,
    this.created,
  });

  factory ContainerInfo.fromJson(Map<String, dynamic> json) {
    return ContainerInfo(
      id: (json['id'] ?? '').toString(),
      name: (json['name'] ?? '').toString(),
      image: (json['image'] ?? '').toString(),
      state: (json['state'] ?? '').toString(),
      status: (json['status'] ?? '').toString(),
      engine: (json['engine'] ?? '').toString(),
      // Ports shape varies per engine; keep the raw payload for display.
      ports: json['ports'],
      created: json['created'] == null
          ? null
          : DateTime.tryParse(json['created'].toString()),
    );
  }

  final String id;
  final String name;
  final String image;
  final String state;
  final String status;
  final String engine;

  /// Raw ports payload (list, map or null depending on engine output).
  final Object? ports;
  final DateTime? created;
}

/// Paged envelope used by every /api/v1 collection endpoint.
class Paged<T> {
  const Paged({
    required this.items,
    required this.total,
    required this.offset,
    required this.limit,
  });

  factory Paged.fromJson(
    Map<String, dynamic> json,
    T Function(Map<String, dynamic>) parseItem,
  ) {
    final rawItems = json['items'];
    return Paged<T>(
      items: rawItems is List
          ? rawItems
              .whereType<Map<String, dynamic>>()
              .map(parseItem)
              .toList(growable: false)
          : const <Never>[],
      total: _asInt(json['total']),
      offset: _asInt(json['offset']),
      limit: _asInt(json['limit']),
    );
  }

  final List<T> items;
  final int total;
  final int offset;
  final int limit;
}

/// Response of GET /api/v1/snapshot.
class Snapshot {
  const Snapshot({
    required this.running,
    required this.stopped,
    required this.images,
    required this.volumes,
    required this.networks,
    required this.pods,
    required this.partialErrors,
    required this.generatedAt,
  });

  factory Snapshot.fromJson(Map<String, dynamic> json) {
    List<ContainerInfo> parseContainers(Object? raw) => raw is List
        ? raw.whereType<Map<String, dynamic>>().map(ContainerInfo.fromJson).toList(growable: false)
        : const <ContainerInfo>[];

    return Snapshot(
      running: parseContainers(json['running']),
      stopped: parseContainers(json['stopped']),
      images: _count(json['images']),
      volumes: _count(json['volumes']),
      networks: _count(json['networks']),
      pods: _count(json['pods']),
      partialErrors: json['partial_errors'] is List
          ? (json['partial_errors'] as List).map((e) => e.toString()).toList(growable: false)
          : const <String>[],
      generatedAt: json['generated_at'] == null
          ? null
          : DateTime.tryParse(json['generated_at'].toString()),
    );
  }

  final List<ContainerInfo> running;
  final List<ContainerInfo> stopped;
  final int images;
  final int volumes;
  final int networks;
  final int pods;
  final List<String> partialErrors;
  final DateTime? generatedAt;
}

/// Response of GET /api/v1/containers/{id}/logs.
class LogPage {
  const LogPage({required this.logs});

  factory LogPage.fromJson(Map<String, dynamic> json) {
    final raw = json['logs'];
    return LogPage(
      logs: raw is List ? raw.map((l) => l.toString()).toList(growable: false) : const <String>[],
    );
  }

  final List<String> logs;
}

/// Response of GET /api/v1/containers/{id}/inspect.
///
/// The server pre-redacts secrets before returning [output].
class InspectResult {
  const InspectResult({required this.output});

  factory InspectResult.fromJson(Map<String, dynamic> json) {
    return InspectResult(output: (json['output'] ?? '').toString());
  }

  final String output;
}

int _asInt(Object? value) => value is num ? value.toInt() : 0;

/// Accepts either a count (int) or a collection (length), tolerating both
/// snapshot encodings.
int _count(Object? value) {
  if (value is num) return value.toInt();
  if (value is List) return value.length;
  if (value is Map) return value.length;
  return 0;
}
