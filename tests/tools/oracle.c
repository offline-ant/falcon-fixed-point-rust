/* PUBLIC-INPUT TEST EXECUTABLE. Never handles user-provided data or operator
 * keys. Same master schedule/frames as esp-pq qualification/falcon_transcript.c.
 * Includes the complete encoded synthetic secret keys for byte comparisons.
 * No code from this executable is compiled or linked into the Rust crate. */
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include "inner.h"
#include "fndsa.h"

enum { SK = FNDSA_SIGN_KEY_SIZE(9), PK = FNDSA_VRFY_KEY_SIZE(9),
       SIG = FNDSA_SIGNATURE_SIZE(9) };
_Static_assert(SK == 1345 && PK == 897 && SIG == 666, "unexpected encoding size");
#define LACE "lace-\xf0\x9f\x96\xa7"
static const char ctx[] = LACE "/Q";

static void xof(const char *domain, const uint8_t key[32],
                const uint8_t *input, size_t ilen, uint8_t *out, size_t n) {
    uint8_t dlen = (uint8_t)strlen(domain);
    shake_context s;
    shake_init(&s, 256);
    shake_inject(&s, &dlen, 1);
    shake_inject(&s, domain, dlen);
    shake_inject(&s, key, 32);
    if (ilen) shake_inject(&s, input, ilen);
    shake_flip(&s);
    shake_extract(&s, out, n);
}
static void emit(const uint8_t *p, size_t len) {
    if (fwrite(p, 1, len, stdout) != len) exit(EXIT_FAILURE);
}
/* Boundary KATs on master 00: an empty message/context, and a 255-byte
 * context with 137-byte message and known rejection of attempt zero. */
static int edges(const uint8_t sk[SK], const uint8_t pk[PK]) {
    uint8_t context[255], message[137], draw[40], sig[SIG];
    for (unsigned i = 0; i < sizeof context; ++i) context[i] = (uint8_t)i;
    for (unsigned i = 0; i < sizeof message; ++i) message[i] = (uint8_t)(3*i+1);
    for (unsigned i = 0; i < sizeof draw; ++i) draw[i] = (uint8_t)(17*i+1);
    for (unsigned i = 0; i < 4; ++i) draw[i] = (uint8_t)(654u >> (8*i));
    for (unsigned i = 0; i < 2; ++i) {
        size_t clen = i ? sizeof context : 0, mlen = i ? sizeof message : 0;
        if (fndsa_sign_seeded(sk, SK, context, clen, FNDSA_HASH_ID_RAW,
            message, mlen, draw, sizeof draw, sig, SIG) != SIG ||
            !fndsa_verify(sig, SIG, pk, PK, context, clen, FNDSA_HASH_ID_RAW,
            message, mlen)) return EXIT_FAILURE;
        emit(sig, SIG);
    }
    return fflush(stdout) == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
}
int main(int argc, char **argv) {
    if (argc == 2 && !strcmp(argv[1], "--keys512")) {
        /* Same public masters as c/qual/reference.py: i as LE256. */
        for (unsigned i = 0; i < 512; ++i) {
            uint8_t master[32] = {0}, kg[32], sk[SK], pk[PK];
            master[0] = (uint8_t)i; master[1] = (uint8_t)(i >> 8);
            xof(LACE "/key/Q/falcon", master, NULL, 0, kg, 32);
            fndsa_keygen_seeded(9, kg, 32, sk, pk);
            emit(kg, sizeof kg); emit(sk, SK); emit(pk, PK);
        }
        return fflush(stdout) == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
    }
    int edge_mode = argc == 2 && !strcmp(argv[1], "--edges");
    if (argc != 1 && !edge_mode) return EXIT_FAILURE;
    for (unsigned i = 0; i < 24; ++i) {
        uint8_t master[32], kg[32], dk[32], sk[SK], pk[PK];
        memset(master, i, 32);
        xof(LACE "/key/Q/falcon", master, NULL, 0, kg, 32);
        xof(LACE "/key/Q/falcon/sign", master, NULL, 0, dk, 32);
        fndsa_keygen_seeded(9, kg, 32, sk, pk);
        if (edge_mode) return edges(sk, pk);
        emit(kg, sizeof kg); emit(sk, SK); emit(pk, PK);
        for (uint8_t j = 0; j < 3; j++) {
            uint8_t msg[64], draw[40], sig[SIG];
            xof("test/falcon/message", master, &j, 1, msg, sizeof msg);
            emit(msg, sizeof msg);
            for (int a = 0; a < 2; ++a) {
                xof(a ? "test/falcon/alternate" : LACE "/mark/Q/falcon",
                    dk, msg, sizeof msg, draw, sizeof draw);
                if (fndsa_sign_seeded(sk, SK, ctx, sizeof ctx-1, FNDSA_HASH_ID_RAW,
                    msg, sizeof msg, draw, sizeof draw, sig, SIG) != SIG ||
                    !fndsa_verify(sig, SIG, pk, PK, ctx, sizeof ctx-1,
                    FNDSA_HASH_ID_RAW, msg, sizeof msg)) return EXIT_FAILURE;
                emit(draw, sizeof draw); emit(sig, SIG);
            }
        }
    }
    return fflush(stdout) == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
}
