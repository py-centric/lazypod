import 'dart:convert';
import 'dart:typed_data';

import 'package:dio/dio.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lazypod_mobile/core/api/api_client.dart';

/// Minimal HttpClientAdapter stub capturing outgoing requests and serving
/// canned responses, so no real socket is opened in tests.
class StubAdapter implements HttpClientAdapter {
  StubAdapter(this.handler);

  final ResponseBody Function(RequestOptions options) handler;
  final List<RequestOptions> requests = [];

  @override
  Future<ResponseBody> fetch(
    RequestOptions options,
    Stream<Uint8List>? requestStream,
    Future<void>? cancelFuture,
  ) async {
    requests.add(options);
    return handler(options);
  }

  @override
  void close({bool force = false}) {}

  Map<String, dynamic>? get lastJsonHeaders => null;
}

ResponseBody jsonResponse(int statusCode, Map<String, dynamic> body) {
  return ResponseBody.fromString(
    jsonEncode(body),
    statusCode,
    headers: {
      Headers.contentTypeHeader: [Headers.jsonContentType],
    },
  );
}

ApiClient clientWith(
  StubAdapter adapter, {
  String? token,
}) {
  final dio = Dio();
  dio.httpClientAdapter = adapter;
  return ApiClient(
    resolveBaseUri: () => Uri.parse('http://unit.test:8080'),
    readToken: () async => token,
    dioOverride: dio,
  );
}

void main() {
  group('ApiClient', () {
    test('injects Authorization header from the token reader', () async {
      final adapter = StubAdapter((options) => jsonResponse(200, {
            'name': 'lazypod-server',
            'version': '0.1.0',
            'api_version': 'v1',
            'capabilities': ['actions'],
          }));
      final client = clientWith(adapter, token: 'tok42');

      final version = await client.version();

      expect(adapter.requests, hasLength(1));
      expect(
        adapter.requests.single.headers[kAuthorizationHeader],
        'Bearer tok42',
      );
      expect(version.name, 'lazypod-server');
      expect(version.apiVersion, 'v1');
      expect(version.hasActions, isTrue);
    });

    test('omits Authorization header when no token is stored', () async {
      final adapter = StubAdapter(
          (options) => jsonResponse(200, {'status': 'ok'}));
      final client = clientWith(adapter, token: null);

      final health = await client.health();

      expect(health.status, 'ok');
      expect(
        adapter.requests.single.headers.containsKey(kAuthorizationHeader),
        isFalse,
      );
    });

    test('maps 401 responses to AuthFailure', () async {
      final adapter = StubAdapter((options) => jsonResponse(401, {
            'error': 'unauthorized',
            'message': 'bad or expired token',
            'request_id': 'req_1',
          }));
      final client = clientWith(adapter, token: 'stale');

      await expectLater(
        client.snapshot(),
        throwsA(isA<AuthFailure>()
            .having((f) => f.message, 'message', 'bad or expired token')),
      );
    });

    test('maps server error envelopes to ApiException with request id',
        () async {
      final adapter = StubAdapter((options) => jsonResponse(500, {
            'error': 'internal',
            'message': 'boom',
            'request_id': 'req_2',
          }));
      final client = clientWith(adapter, token: 'ok');

      await expectLater(
        client.snapshot(),
        throwsA(isA<ApiException>()
            .having((e) => e.code, 'code', 'internal')
            .having((e) => e.requestId, 'requestId', 'req_2')
            .having((e) => e.statusCode, 'statusCode', 500)),
      );
    });

    test('paged container listing parses items and totals', () async {
      final adapter = StubAdapter((options) {
        expect(options.uri.path, '/api/v1/containers');
        expect(options.uri.queryParameters['offset'], '25');
        expect(options.uri.queryParameters['limit'], '25');
        return jsonResponse(200, {
          'items': [
            {
              'id': 'abc123',
              'name': 'web',
              'image': 'nginx:latest',
              'state': 'running',
              'status': 'Up 2 hours',
              'engine': 'docker',
              'ports': [
                {'host': 8080, 'container': 80}
              ],
              'created': '2026-08-01T10:00:00Z',
            }
          ],
          'total': 3,
          'offset': 25,
          'limit': 25,
        });
      });
      final client = clientWith(adapter, token: 'tok');

      final page = await client.containersPage(offset: 25, limit: 25);

      expect(page.total, 3);
      expect(page.items.single.id, 'abc123');
      expect(page.items.single.state, 'running');
      expect(page.items.single.engine, 'docker');
      expect(page.offset, 25);
    });
  });
}
