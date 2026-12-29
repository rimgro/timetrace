package app.timetrace;

import static org.junit.Assert.*;

import java.util.*;
import org.json.*;
import org.junit.Test;

public class AndroidRegressionTest {
  @Test
  public void minuteSurvivesHomeSleepAndServiceRestart() {
    Map<String, Long> saved = new HashMap<>();
    Passes passes = new Passes(saved, saved::put);
    passes.grant("video", "", 60000);
    for (int i = 0; i < 15; i++) passes.foreground("video", "", i * 1000L);
    passes.foreground("home", "", 15000);
    passes.foreground("", "", 300000);
    assertEquals(Long.valueOf(45000), saved.get("video/"));
    passes = new Passes(saved, saved::put);
    for (int i = 0; i < 45; i++) {
      passes.foreground("video", "", 600000 + i * 1000L);
      assertTrue(passes.allows("video", ""));
    }
    passes.foreground("video", "", 645000);
    assertFalse(passes.allows("video", ""));
  }

  @Test
  public void sitePassIsIndependentOfOtherSitesAndRules() {
    Passes p = new Passes(Collections.emptyMap(), (k, v) -> {});
    p.grant("browser", "a.com", 1000);
    p.foreground("browser", "b.com", 0);
    p.foreground("browser", "b.com", 5000);
    p.revoke("@b.com", Collections.emptySet());
    assertTrue(p.allows("browser", "a.com"));
    assertFalse(p.allows("browser", "b.com"));
    p.revoke("@a.com", Collections.emptySet());
    assertFalse(p.allows("browser", "a.com"));
  }

  private Plan parse(String json) throws JSONException {
    return new Plan(
        new JSONObject(json),
        Collections.singletonMap("com.video", "TikTok"),
        Collections.singletonMap("#Видео", Collections.singleton("com.video")),
        false,
        false,
        Collections.emptySet(),
        35);
  }

  @Test
  public void changeMinutesWithoutReplacingGroup() throws JSONException {
    Plan p = parse("{limits:[{id:'#Видео',minutes:'15'}]}");
    assertEquals(Collections.singleton("com.video"), p.groups.get("#Видео"));
    assertEquals(Integer.valueOf(15), p.limits.get("#Видео"));
  }

  @Test
  public void resolveAppLabelAndKeepValidation() throws JSONException {
    Plan p =
        parse(
            "{limits:[{id:'TikTok',minutes:10.0}],enabled:true,selection:{all:false,apps:['TikTok']}}");
    assertTrue(p.limits.containsKey(":com.video"));
    assertEquals(Collections.singleton("com.video"), p.apps);
    for (String invalid :
        Arrays.asList(
            "{limits:[{id:'TikTok',minutes:1.5}]}",
            "{limits:[{id:'Unknown',minutes:10}]}",
            "{limits:[{id:'TikTok',minutes:1441}]}",
            "{focus:'study',enabled:true}",
            "{auto:'yes'}",
            "{seconds:21}")) {
      assertThrows(JSONException.class, () -> parse(invalid));
    }
  }
}
