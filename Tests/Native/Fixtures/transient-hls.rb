# The local VOD contains 72 seconds of a generated colour pattern (H.264, 96 × 54, 8 fps)
# and a 440 Hz tone (AAC). Its 36 independently decodable, two-second segments use
# consecutive timestamps. No provider, account or external media is involved.
def mount_transient_hls(server, directory)
  media = File.join(directory, 'hls')
  server.mount_proc('/outage.m3u8') do |_request, response|
    response['Content-Type'] = 'application/vnd.apple.mpegurl'
    response['Cache-Control'] = 'no-store'
    response.body = File.binread(File.join(media, 'outage.m3u8'))
  end
  server.mount_proc('/qa-segments') do |request, response|
    match = %r{\A/qa-segments/([0-9]{3})\.ts\z}.match(request.path)
    segment = match && File.join(media, match[1] + '.ts')
    if !segment || !File.file?(segment)
      response.status = 404
    elsif match[1].to_i >= 6 && File.exist?(File.join(directory, 'armed')) && !File.exist?(File.join(directory, 'restored'))
      File.write(File.join(directory, 'cut'), match[1])
      response.status = 503
      response['Retry-After'] = '1'
      response['Cache-Control'] = 'no-store'
    else
      sleep 0.3
      response['Content-Type'] = 'video/mp2t'
      response.body = File.binread(segment)
    end
  end
end
