import json
import re

METADATA = 'share/coakka-http-runtime/coakka-http-runtime.artifact.json'


def read_sdk_lock(path, version, targets):
    """Return the release lock, keeping the SDK and connector versions separate."""
    lock = json.loads(path.read_bytes())
    if (version is not None and lock["version"] != version) or lock["abi"] != 10:
        raise ValueError("Native SDK lock must match the release version and ABI 10")
    version = lock["version"]
    schema = lock["schema"]
    if schema == "coakka.http-connector-runtime-sdk-lock.v2":
        if any(row["artifact"]["source_revision"] != lock["source_revision"]
               for row in lock["artifacts"]):
            raise ValueError("Legacy SDK lock must use one producing revision")
    elif schema == "coakka.http-connector-runtime-sdk-lock.v3":
        sdk = lock["sdk_version"]
        if (not re.fullmatch(r"(?:0|[1-9][0-9]*)(?:[.](?:0|[1-9][0-9]*)){2}", sdk)
                or sdk.rsplit(".", 1)[0] != version.rsplit(".", 1)[0]
                or lock["core_generation"] != sdk.rsplit(".", 1)[0]
                or not re.fullmatch(r"[0-9a-f]{40}", lock["qualification_commit"])):
            raise ValueError("SDK version, Core generation or qualification commit is invalid")
        for row in lock["artifacts"]:
            artifact = row["artifact"]
            if (not re.fullmatch(r"[0-9a-f]{40}", artifact["source_revision"])
                    or not re.fullmatch(r"[0-9a-f]{64}", artifact["sha256"])
                    or not re.fullmatch(r"[0-9a-f]{64}", row["archive_sha256"])
                    or not re.fullmatch(r"[a-z0-9_.-]+[.]tar[.]gz", row["archive"])):
                raise ValueError("Invalid qualified SDK archive or producing revision")
        headers = lock["headers_sha256"]
        if (set(headers) != {"host.h", "execution.h", "request_control.h"}
                or any(not re.fullmatch(r"[0-9a-f]{64}", digest) for digest in headers.values())):
            raise ValueError("Native SDK lock must cover all public headers")
    else:
        raise ValueError("Unknown native SDK lock schema")
    rows = [row["artifact"] for row in lock["artifacts"]]
    pinned_targets = {artifact["target"] for artifact in rows}
    if len(pinned_targets) != len(rows) or pinned_targets != set(targets):
        raise ValueError("Native SDK lock must cover every target exactly once")
    return lock
