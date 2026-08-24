import 'dart:convert';

import 'package:dio/dio.dart';

import '../models/models.dart';

/// Header key used for bearer credentials.
const String kAuthorizationHeader = 'Authorization';

/// Raised when the server answers 401: the stored token is missing,
/// malformed or expired and the user must pair again.
class AuthFailure implements Exception {
  const AuthFailure(this.message);

  final String message;

  @override
  String toString() => 'AuthFailure: $message';
}

/// Any other API level failure, carrying the server error envelope
/// (`{"error": code, "message": ..., "request_id": ...}`) when available.
class ApiException implements Exception {
  const ApiException({
    required this.code,
    required this.message,
    required this.requestId,
    this.statusCode,
  });

  final String code;
  final String message;
  final String requestId;
  final int? statusCode;

  @override
  String toString() => 'ApiException($code): $message (request_id: $requestId)';
}

/// Dio based HTTP client for the LazyPod v1 contract.
///
/// - Injects `Authorization: Bearer <token>` on every request when a token
///   is available.
/// - Maps 401 responses to [AuthFailure] so the UI can force re-pairing.
/// - Maps every other non-2xx to [ApiException] using the server envelope.
///
/// The base URI is resolved per request via [resolveBaseUri] so pairing can
/// change the target server without rebuilding providers.
class ApiClient {
  ApiClient({
    required Uri Function() resolveBaseUri,
    required Future<String?> Function() readToken,
    Dio? dioOverride,
  })  : _resolveBaseUri = resolveBaseUri,
        _dio = attachAuthInterceptor(
          dioOverride ?? defaultDio(resolveBaseUri()),
          readToken,
        );

  final Dio _dio;
  final Uri Function() _resolveBaseUri;

  /// Freshly configured Dio with sane timeouts for the LazyPod contract.
  static Dio defaultDio(Uri baseUri) {
    return Dio(
      BaseOptions(
        baseUrl: baseUri.toString(),
        connectTimeout: const Duration(seconds: 10),
        receiveTimeout: const Duration(seconds: 30),
        responseType: ResponseType.json,
      ),
    );
  }

  /// Builds the shared Dio instance with bearer injection attached.
  static Dio buildDio({
    required Uri baseUri,
    required Future<String?> Function() readToken,
  }) =>
      attachAuthInterceptor(defaultDio(baseUri), readToken);

  /// Adds the per-request `Authorization: Bearer <token>` interceptor.
  static Dio attachAuthInterceptor(
    Dio dio,
    Future<String?> Function() readToken,
  ) {
    dio.interceptors.add(
      InterceptorsWrapper(
        onRequest: (options, handler) async {
          final token = await readToken();
          if (token != null && token.isNotEmpty) {
            options.headers[kAuthorizationHeader] = 'Bearer $token';
          }
          handler.next(options);
        },
      ),
    );
    return dio;
  }

  Future<Map<String, dynamic>> _getJson(
    String path, {
    Map<String, dynamic>? query,
  }) async {
    try {
      // Absolute URL so a freshly paired server is picked up immediately.
      final uri = _buildUri(path, query: query);
      final response = await _dio.getUri<Map<String, dynamic>>(uri);
      return response.data ?? <String, dynamic>{};
    } on DioException catch (error) {
      throw mapDioException(error);
    }
  }

  Future<void> _post(String path, {Map<String, dynamic>? query}) async {
    try {
      final uri = _buildUri(path, query: query);
      await _dio.postUri<void>(uri);
    } on DioException catch (error) {
      throw mapDioException(error);
    }
  }

  Uri _buildUri(String path, {Map<String, dynamic>? query}) {
    final base = _resolveBaseUri();
    final effectiveQuery = (query == null || query.isEmpty)
        ? null
        : query.map((k, v) => MapEntry(k, v.toString()));
    return base.replace(
      path: _joinPath(path),
      queryParameters: effectiveQuery,
    );
  }

  String _joinPath(String path) {
    final base = _resolveBaseUri();
    final basePath = base.path.endsWith('/')
        ? base.path.substring(0, base.path.length - 1)
        : base.path;
    return '$basePath$path';
  }

  // ---------------------------------------------------------------------------
  // Typed endpoint methods (mirroring contracts/api/v1/openapi.yaml)
  // ---------------------------------------------------------------------------

  Future<HealthInfo> health() async =>
      HealthInfo.fromJson(await _getJson('/healthz'));

  Future<ServerVersion> version() async =>
      ServerVersion.fromJson(await _getJson('/version'));

  Future<Snapshot> snapshot() async =>
      Snapshot.fromJson(await _getJson('/api/v1/snapshot'));

  /// Lightweight authenticated probe used by pairing: proves the bearer
  /// token is accepted without downloading the full inventory.
  Future<void> verifyCredentials() async {
    await _getJson('/api/v1/containers', query: {'limit': 1});
  }

  /// Generic paged collection fetch for containers|images|volumes|networks|pods.
  Future<Paged<T>> page<T>(
    String kind,
    T Function(Map<String, dynamic>) parseItem, {
    int offset = 0,
    int limit = 25,
    String? engine,
  }) async {
    final json = await _getJson(
      '/api/v1/$kind',
      query: {
        'offset': offset,
        'limit': limit,
        if (engine != null && engine.isNotEmpty) 'engine': engine,
      },
    );
    return Paged<T>.fromJson(json, parseItem);
  }

  Future<Paged<ContainerInfo>> containersPage({
    int offset = 0,
    int limit = 25,
    String? engine,
  }) =>
      page('containers', ContainerInfo.fromJson,
          offset: offset, limit: limit, engine: engine);

  Future<LogPage> logs(String id, {String? engine, int tail = 200}) async {
    final json = await _getJson(
      '/api/v1/containers/$id/logs',
      query: {
        if (engine != null && engine.isNotEmpty) 'engine': engine,
        'tail': tail,
      },
    );
    return LogPage.fromJson(json);
  }

  /// Inspect output; secrets are pre-redacted by the server.
  Future<InspectResult> inspect(String id, {String? engine}) async {
    final json = await _getJson(
      '/api/v1/containers/$id/inspect',
      query: {
        if (engine != null && engine.isNotEmpty) 'engine': engine,
      },
    );
    return InspectResult.fromJson(json);
  }

  /// Dispatches start|stop. Only call when /version advertises the
  /// "actions" capability, otherwise the route does not exist (404).
  ///
  /// [engine] is mandatory: the server validates it against its
  /// startup-detected allowlist and rejects unknown values.
  Future<void> dispatchAction(
    String kind,
    String id,
    String action, {
    required String engine,
  }) =>
      _post(
        '/api/v1/$kind/$id/actions/$action',
        query: {'engine': engine},
      );

  // ---------------------------------------------------------------------------
  // Error mapping
  // ---------------------------------------------------------------------------

  /// Converts transport/status failures into typed exceptions.
  AuthFailure authFailureFrom(DioException error) {
    final parsed = _parseEnvelope(error.response?.data);
    return AuthFailure(parsed?['message']?.toString() ??
        error.message ??
        'Unauthorized');
  }

  ApiException mapDioException(DioException error) {
    final response = error.response;
    if (response?.statusCode == 401) {
      throw authFailureFrom(error);
    }
    final parsed = response == null ? null : _parseEnvelope(response.data);
    if (response != null) {
      return ApiException(
        code: parsed?['error']?.toString() ?? 'http_${response.statusCode}',
        message: parsed?['message']?.toString() ??
            error.message ??
            'HTTP ${response.statusCode}',
        requestId: parsed?['request_id']?.toString() ?? '',
        statusCode: response.statusCode,
      );
    }
    return ApiException(
      code: 'network',
      message: error.message ?? 'Network request failed',
      requestId: '',
    );
  }

  Map<String, dynamic>? _parseEnvelope(Object? body) {
    if (body is Map<String, dynamic>) return body;
    if (body is String) {
      try {
        final decoded = const JsonDecoder().convert(body);
        if (decoded is Map<String, dynamic>) return decoded;
      } on FormatException {
        return null;
      }
    }
    return null;
  }
}
